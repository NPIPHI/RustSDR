use std::sync::Arc;
use std::time::Instant;
use wgpu::util::DeviceExt;
use winit::{
    event_loop::ActiveEventLoop,
    keyboard::KeyCode,
    window::Window
};
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use crate::scene::{PlotRender, Scene};
use crate::vertex::{Vertex, View};

pub struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    is_surface_configured: bool,
    pub(crate) window: Arc<Window>,

    scene: Scene,
    render_pipeline: wgpu::RenderPipeline,

    view: View,

    clicked: bool,
    last_pos: PhysicalPosition<f64>,
    start_t: Instant,
    iq_count: usize,
}
impl State {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance.create_surface(window.clone())?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            }).await?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                required_limits: adapter.limits(),
                memory_hints: Default::default(),
                trace: wgpu::Trace::Off,
            }).await?;
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps.formats.iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: surface_caps.present_modes[0],
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        let spring_shader = device.create_shader_module(wgpu::include_wgsl!("shaders/shader.wgsl"));
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }
            ],
        });

        let render_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Render Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let spring_render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &spring_shader,
                entry_point: Some("spring_vs_main"),
                buffers: &[
                    Vertex::desc(),
                ],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &spring_shader,
                entry_point: Some("spring_fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineStrip,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });


        let view_buffer = device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("View buffer"),
                contents: &[0;16],
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }
        );

        let view_buffer_bind = device.create_bind_group(&wgpu::BindGroupDescriptor{
            label: None,
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding{
                        buffer: &view_buffer,
                        offset: 0,
                        size: None,
                    }) }
            ],
        });

        let view = View::new([0.0,0.0], [1.0,1.0]);
        let scene = Scene::new(view_buffer, bind_group_layout, view_buffer_bind);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            is_surface_configured: false,
            render_pipeline: spring_render_pipeline,
            window,
            scene,
            view,
            clicked: false,
            last_pos: PhysicalPosition::new(0.0,0.0),
            start_t: Instant::now(),
            iq_count: 0,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.is_surface_configured = true;
        }
    }

    pub fn update(& mut self) {
        self.queue.write_buffer(&self.scene.view, 0, bytemuck::bytes_of(&self.view));
    }

    pub fn add_plot(&mut self, iq_arr: &[f32]) {
        let mut verts = Vec::with_capacity(iq_arr.len());
        for (idx, val) in iq_arr.iter().enumerate() {
            verts.push(Vertex::new([idx as f32, *val]));
        }
        let h_range = [0.0, iq_arr.len() as f32];
        let v_range = [iq_arr.iter().cloned().reduce(f32::min).unwrap(),
                               iq_arr.iter().cloned().reduce(f32::max).unwrap()];

        self.view.zoom = [1.0 / (h_range[1] - h_range[0]), 1.0 / (v_range[1] - v_range[0])];
        self.view.offset = [-(h_range[1] + h_range[0]) / 2.0, -(v_range[1] + v_range[0]) / 2.0];
        println!("{:?}", self.view);

        let buffer = self.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("mag buffer"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
            }
        );

        let pts = PlotRender{
            buffer,
            vert_count: verts.len() as u32,
        };

        self.scene.items.push(pts);
    }

    pub fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        self.window.request_redraw();

        if !self.is_surface_configured {
            return Ok(());
        }

        let output = self.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder")
        });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.2,
                            b: 0.3,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            for item in &self.scene.items {
                render_pass.set_pipeline(&self.render_pipeline);
                render_pass.set_vertex_buffer(0, item.buffer.slice(..));
                render_pass.set_bind_group(0, &self.scene.bind, &[]);
                render_pass.draw(0..item.vert_count,0..1);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(())
    }

    pub(crate) fn handle_key(&self, event_loop: &ActiveEventLoop, code: KeyCode, is_pressed: bool) {
        match (code, is_pressed) {
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }

    pub(crate) fn handle_mouse_move(&mut self, pos: PhysicalPosition<f64>) {

        if self.clicked {
            let dx = pos.x - self.last_pos.x;
            let dy = pos.y - self.last_pos.y;

            self.view.offset[0] += dx as f32 / self.config.width as f32 * 2.0 / self.view.zoom[0];
            self.view.offset[1] -= dy as f32 / self.config.height as f32 * 2.0 / self.view.zoom[1];
        }
        self.last_pos = pos;
    }

    pub(crate) fn handle_mouse_scroll(&mut self, delta: MouseScrollDelta) {
        match delta {
            MouseScrollDelta::PixelDelta(dx) => {println!("{dx:?}")},
            MouseScrollDelta::LineDelta(dx,dy) => {self.zoom_by(1.1f32.powf(dy))}
        }
    }
    pub(crate) fn handle_mouse_click(&mut self, state: ElementState, button: MouseButton) {
        match (button, state) {
            (MouseButton::Left, ElementState::Pressed) => self.clicked = true,
            (MouseButton::Left, ElementState::Released) => self.clicked = false,
            _ => {}
        }
    }

    pub(crate) fn stream_iq(&mut self, iq: &[u8]) {
        self.iq_count += iq.len() * 8;
        let now = Instant::now();
        println!("{}, ({})", self.iq_count as f64 / (now-self.start_t).as_secs_f64(), iq.len() * 8);
    }

    fn zoom_by(&mut self, factor: f32) {
        self.view.zoom[0] *= factor;
        self.view.zoom[1] *= factor;
    }
}