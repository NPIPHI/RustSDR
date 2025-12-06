mod state;
mod vertex;
mod scene;
mod rtl_stream;

use std::sync::{mpsc, Arc};
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window
};
use winit::window::WindowId;
use vertex::Vertex;
use state::State;
use scene::Scene;
use crate::rtl_stream::stream_sdr;

// use num_complex::Complex32;
pub struct App {
    state: Option<State>,
    iq_rx: Receiver<Vec<u8>>
}

impl App {
    pub fn new(iq_rx: Receiver<Vec<u8>>) -> Self {
        Self {
            state: None,
            iq_rx
        }
    }
}

impl ApplicationHandler<State> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window_attributes = Window::default_attributes();

        let window = Arc::new (event_loop.create_window(window_attributes).unwrap());
        let state = pollster::block_on(State::new(window)).unwrap();
        self.state = Some(state);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: State) {
        panic!("USER EVENT");
        // self.state = Some(event)
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        let state = match &mut self.state {
            Some(canvas) => canvas,
            None => return,
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                loop {
                    if let Ok(iq) = self.iq_rx.try_recv() {
                        state.stream_iq(&iq);
                    } else {
                        break;
                    }
                }
                state.update();
                match state.render() {
                    Ok(_) => {},
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        let size = state.window.inner_size();
                        state.resize(size.width, size.height);
                    }
                    Err(e) => {
                        log::error!("Unable to render {e}");
                    }
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: key_state,
                        ..
                    },
                ..
            } => state.handle_key(event_loop, code, key_state.is_pressed()),
            WindowEvent::CursorMoved { device_id, position } => {
                state.handle_mouse_move(position);
            }
            WindowEvent::MouseWheel { device_id, delta, phase } => {
                state.handle_mouse_scroll(delta);
            }
            WindowEvent::MouseInput { device_id, state: s, button} => {
                state.handle_mouse_click(s, button);
            }
            WindowEvent::DroppedFile(f) => {
                println!("{f:?}");
            }
            _ => {}
        }
    }
}

pub fn run() -> anyhow::Result<()> {
    env_logger::init();
    static SHUTDOWN: AtomicBool = AtomicBool::new(false);
    let (tx,rx) = mpsc::channel();
    let stream_thread = std::thread::spawn(move || stream_sdr(&SHUTDOWN, tx));
    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new(rx);
    event_loop.run_app(&mut app)?;

    SHUTDOWN.store(true, Relaxed);

    stream_thread.join().unwrap();
    Ok(())
}
fn main() {
    run().unwrap();
}
