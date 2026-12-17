@group(0) @binding(1) var<storage, read_write> counter: u32;

@compute @workgroup_size(1)
fn update() {
    counter += 100u;
}
