pub struct PlotRender {
    pub buffer: wgpu::Buffer,
    pub vert_count: u32,
}

pub struct Scene {
    pub items: Vec<PlotRender>,
    pub view: wgpu::Buffer,
    pub bind_layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
}

impl Scene {
    pub fn new(view: wgpu::Buffer, bind_layout: wgpu::BindGroupLayout, bind: wgpu::BindGroup) -> Self {
        Self { items: vec![], view, bind_layout, bind }
    }
}