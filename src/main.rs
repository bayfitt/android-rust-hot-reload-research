use std::{borrow::Cow, num::NonZeroU64, sync::mpsc};

const COUNTER_BYTES: u64 = 4;
const FIRST: &str = include_str!("../shaders/first.wgsl");
const REPLACEMENT: &str = include_str!("../shaders/replacement.wgsl");
const INCOMPATIBLE: &str = include_str!("../shaders/incompatible.wgsl");

async fn compile(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    source: &str,
) -> Result<wgpu::ComputePipeline, wgpu::Error> {
    let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("counter shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(source)),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("counter pipeline"),
        layout: Some(layout),
        module: &module,
        entry_point: Some("update"),
        compilation_options: Default::default(),
        cache: None,
    });
    match errors.pop().await {
        Some(error) => Err(error),
        None => Ok(pipeline),
    }
}

fn step(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::ComputePipeline,
    group: &wgpu::BindGroup,
    counter: &wgpu::Buffer,
    readback: &wgpu::Buffer,
) -> u32 {
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(counter, 0, readback, 0, COUNTER_BYTES);
    queue.submit([encoder.finish()]);

    let slice = readback.slice(..);
    let (sender, receiver) = mpsc::sync_channel(1);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        sender.send(result).expect("readback receiver was dropped");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll failed");
    receiver
        .recv()
        .expect("missing mapping callback")
        .expect("map failed");
    let bytes = slice.get_mapped_range().expect("counter was not mapped");
    let value = u32::from_le_bytes((&bytes[..4]).try_into().unwrap());
    drop(bytes);
    readback.unmap();
    value
}

fn main() {
    pollster::block_on(async {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&Default::default())
            .await
            .expect("Vulkan adapter");
        let adapter_info = adapter.get_info();
        assert_eq!(adapter_info.backend, wgpu::Backend::Vulkan);
        let (device, queue) = adapter
            .request_device(&Default::default())
            .await
            .expect("device");
        println!(
            "Backend {:?} · {:?} · {}",
            adapter_info.backend, adapter_info.device_type, adapter_info.name
        );

        let buffers = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("persistent counter contract"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(COUNTER_BYTES),
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("persistent pipeline layout"),
            bind_group_layouts: &[Some(&buffers)],
            immediate_size: 0,
        });
        let counter = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("persistent counter"),
            size: COUNTER_BYTES,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&counter, 0, &0u32.to_le_bytes());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("persistent counter bind group"),
            layout: &buffers,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: counter.as_entire_binding(),
            }],
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("counter readback"),
            size: COUNTER_BYTES,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut active = compile(&device, &layout, FIRST)
            .await
            .expect("initial shader");
        let first = step(&device, &queue, &active, &group, &counter, &readback);
        active = compile(&device, &layout, REPLACEMENT)
            .await
            .expect("replacement shader");
        let replacement = step(&device, &queue, &active, &group, &counter, &readback);
        assert!(
            compile(&device, &layout, INCOMPATIBLE).await.is_err(),
            "invalid patch was accepted"
        );
        let after_rejection = step(&device, &queue, &active, &group, &counter, &readback);
        assert_eq!([first, replacement, after_rejection], [1, 11, 21]);
        println!("Counter after initial shader = {first}");
        println!("Counter after compatible replacement = {replacement}");
        println!(
            "Incompatible binding rejected, counter after the next valid dispatch = {after_rejection}"
        );
    });
}
