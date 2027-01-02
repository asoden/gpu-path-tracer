use anyhow::{Context, Result};
use wgpu::TextureViewDescriptor;
use winit::event::{DeviceEvent, ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::{Window, WindowBuilder};

use crate::algebra::Vec3;
use crate::camera::Camera;
use crate::render::PathTracer;

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;

mod algebra;
mod camera;
mod render;

#[pollster::main]
async fn main() -> Result<()> {
    let event_loop = EventLoop::new()?;
    let window_size = winit::dpi::PhysicalSize::new(WIDTH, HEIGHT);
    let window = WindowBuilder::new()
        .with_inner_size(window_size)
        .with_resizable(false)
        .with_title("GPU Path Tracer".to_string())
        .build(&event_loop)?;

    let (device, queue, surface) = connect_to_gpu(&window).await?;
    let mut renderer = PathTracer::new(device, queue, WIDTH, HEIGHT);
    let mut camera =
        Camera::from_spherical_coords(Vec3::new(0., 0., -1.), Vec3::new(0., 1., 0.), 2., 0., 0.);

    let mut left_mouse_button_pressed = false;
    let mut right_mouse_button_pressed = false;

    event_loop.run(|event, control_handle| {
        control_handle.set_control_flow(ControlFlow::Poll);
        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => control_handle.exit(),
                WindowEvent::RedrawRequested => {
                    // Wait for the next available frame buffer.
                    let frame = surface
                        .get_current_texture()
                        .expect("failed to get current texture");

                    let render_target =
                        frame.texture.create_view(&TextureViewDescriptor::default());

                    renderer.render_frame(&camera, &render_target);

                    frame.present();
                    window.request_redraw();
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    let pressed = state == ElementState::Pressed;
                    match button {
                        MouseButton::Left => left_mouse_button_pressed = pressed,
                        MouseButton::Right => right_mouse_button_pressed = pressed,
                        _ => (),
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    handle_zoom(delta, &mut camera, &mut renderer);
                }
                _ => (),
            },
            Event::DeviceEvent { event, .. } => match event {
                DeviceEvent::MouseWheel { delta } => {
                    handle_zoom(delta, &mut camera, &mut renderer);
                }
                DeviceEvent::MouseMotion { delta: (dx, dy) } => {
                    let dx = dx as f32 * 0.01;
                    let dy = dy as f32 * -0.01;
                    if left_mouse_button_pressed {
                        camera.orbit(dx, dy);
                        renderer.reset_samples();
                    }
                    if right_mouse_button_pressed {
                        camera.pan(dx, dy);
                        renderer.reset_samples();
                    }
                }
                _ => (),
            },
            _ => (),
        }
    })?;

    Ok(())
}

fn handle_zoom(delta: MouseScrollDelta, camera: &mut Camera, renderer: &mut PathTracer) {
    let delta = match delta {
        MouseScrollDelta::PixelDelta(delta) => 0.001 * delta.y as f32,
        MouseScrollDelta::LineDelta(_, y) => y * 0.1,
    };
    camera.zoom(delta);
    renderer.reset_samples();
}

async fn connect_to_gpu(window: &Window) -> Result<(wgpu::Device, wgpu::Queue, wgpu::Surface<'_>)> {
    use wgpu::TextureFormat::Bgra8Unorm;

    // Create an "instance" of wgpu. This is the entry-point to the API.
    let instance = wgpu::Instance::default();

    // Create a drawable "surface" that is associated with the window.
    let surface = instance.create_surface(window)?;

    // Request a GPU that is compatible with the surface. If the system has multiple GPUs then
    // pick the high performance one.
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
        })
        .await
        .context("failed to find a compatible adapter")?;

    // Connect to the GPU. "device" represents the connection to the GPU and allows us to create
    // resources like buffers, textures, and pipelines. "queue" represents the command queue that
    // we use to submit commands to the GPU.
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .context("failed to connect to the GPU")?;

    // Configure the texture memory backing the surface. Our renderer will draw to a surface
    // texture every frame.
    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .into_iter()
        .find(|it| matches!(it, Bgra8Unorm))
        .context("could not find preferred texture format (Rgba8Unorm or Bgra8Unorm)")?;
    let size = window.inner_size();
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size.width,
        height: size.height,
        present_mode: wgpu::PresentMode::AutoVsync,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 3,
    };
    surface.configure(&device, &config);

    Ok((device, queue, surface))
}
