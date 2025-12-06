struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec3<f32>,
};

struct VertexInput {
    @location(0) position: vec2<f32>,
}

struct View {
    offset: vec2<f32>,
    zoom: vec2<f32>,
}

@group(0) @binding(0) var<uniform> view: View;

@vertex
fn spring_vs_main(
    vert: VertexInput,
) -> VertexOutput {
    var out: VertexOutput;
    out.color = vec3(1.0,0.0,0.0);
    let xy = (vert.position + view.offset) * view.zoom;
    out.clip_position = vec4<f32>(xy, 0.0, 1.0);
    return out;
}

@fragment
fn spring_fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}