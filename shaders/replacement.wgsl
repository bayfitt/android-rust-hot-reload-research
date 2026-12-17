@group(0) @binding(0) var<storage, read_write> counter: u32;

@compute @workgroup_size(1)
fn update() {
    counter += 10u;
}
