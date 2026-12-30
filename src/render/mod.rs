//! Draws the 3D stage inside Rune's own frame: the model renders multisampled into a texture,
//! which the compositor paints at the stage's effect slot.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rune::compose::{CacheTrim, Compositor, DeviceKey, Frame};
use rune_gpu as gpu;
use rune_objc::{Retained, metal};

use crate::app::State;
use crate::model::{Generation, mesh};
use crate::scene::Uniforms;

/// The effect slot the stage paints at.
pub const STAGE: u32 = 1;

const SAMPLES: u32 = 4;
const COLOR: gpu::TextureFormat = gpu::TextureFormat::Rgba8Unorm;
const DEPTH: gpu::TextureFormat = gpu::TextureFormat::Depth32Float;
/// Rings of sound waves per cup, as in `scene.wgsl`.
const RINGS: u32 = 7;

/// Everything built once per device.
struct Engine {
    key: DeviceKey,
    solid: gpu::RenderPipeline,
    ground: gpu::RenderPipeline,
    waves: gpu::RenderPipeline,
    geometry: Option<Geometry>,
    uniforms: gpu::Buffer,
    scene: gpu::BindGroup,
    sampler: gpu::Sampler,
    composite: gpu::ShaderModule,
    /// Paint pipelines by the format of the pass they draw in.
    paint: HashMap<gpu::TextureFormat, gpu::RenderPipeline>,
    target: Option<Target>,
}

/// Only the connected pair needs GPU buffers.
struct Geometry {
    generation: Generation,
    vertices: gpu::Buffer,
    indices: gpu::Buffer,
}

impl Geometry {
    fn new(device: &gpu::Device, generation: Generation, mesh: &mesh::Mesh) -> Self {
        use gpu::BufferUsages as B;
        let filled = |label, bytes: &[u8], usage| {
            let buffer = device.create_buffer(&gpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage,
                mapped_at_creation: true,
            });
            buffer.slice(..).get_mapped_range_mut().expect("mapped at creation").copy_from_slice(bytes);
            buffer.unmap();
            buffer
        };
        Self {
            generation,
            vertices: filled("vertices", mesh.vertices, B::VERTEX),
            indices: filled("indices", mesh.indices, B::INDEX),
        }
    }
}

/// The stage's textures, at its size in pixels.
struct Target {
    size: [u32; 2],
    color: gpu::TextureView,
    depth: gpu::TextureView,
    resolved: gpu::TextureView,
    image: gpu::BindGroup,
    /// What the texture shows, so a frame that moves nothing on the stage costs nothing.
    shown: Option<Uniforms>,
}

impl Engine {
    fn new(device: &gpu::Device, key: DeviceKey) -> Engine {
        use gpu::BufferUsages as B;
        rune::gpu::register_wgsl_compiler();
        let module = |label, source: &'static str| {
            device.create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some(label),
                source: gpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let shader = module("scene", include_str!("scene.wgsl"));
        let bindings = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
                ty: gpu::BindingType::Buffer {
                    ty: gpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let attributes = [
            gpu::VertexAttribute { format: gpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            gpu::VertexAttribute { format: gpu::VertexFormat::Snorm16x4, offset: 12, shader_location: 1 },
            gpu::VertexAttribute { format: gpu::VertexFormat::Uint32, offset: 20, shader_location: 2 },
        ];
        let vertex =
            gpu::VertexBufferLayout { array_stride: mesh::STRIDE, step_mode: gpu::VertexStepMode::Vertex, attributes: &attributes };
        let pipeline = |label: &str, vs: &str, fs: &str, solid: bool| {
            let target = gpu::ColorTargetState {
                format: COLOR,
                blend: (!solid).then_some(gpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: gpu::ColorWrites::ALL,
            };
            let buffers = [Some(vertex.clone())];
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: gpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if solid { &buffers } else { &[] },
                },
                fragment: Some(gpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                primitive: gpu::PrimitiveState {
                    topology: if solid { gpu::PrimitiveTopology::TriangleList } else { gpu::PrimitiveTopology::TriangleStrip },
                    ..Default::default()
                },
                depth_stencil: Some(gpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(solid),
                    depth_compare: Some(gpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: gpu::MultisampleState { count: SAMPLES, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        };
        let uniforms = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("scene"),
            size: size_of::<Uniforms>() as u64,
            usage: B::UNIFORM | B::COPY_DST,
            mapped_at_creation: false,
        });
        Engine {
            key,
            solid: pipeline("headphones", "vs", "fs", true),
            ground: pipeline("ground", "ground_vs", "ground_fs", false),
            waves: pipeline("waves", "wave_vs", "wave_fs", false),
            geometry: None,
            scene: device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("scene"),
                layout: &bindings,
                entries: &[gpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
            }),
            uniforms,
            sampler: device.create_sampler(&gpu::SamplerDescriptor {
                mag_filter: gpu::FilterMode::Linear,
                min_filter: gpu::FilterMode::Linear,
                ..Default::default()
            }),
            composite: module("composite", include_str!("composite.wgsl")),
            paint: HashMap::new(),
            target: None,
        }
    }

    /// Renders the stage if it moved since it was last drawn.
    fn draw_stage(
        &mut self,
        device: &gpu::Device,
        queue: &gpu::Queue,
        encoder: &mut gpu::CommandEncoder,
        size: [u32; 2],
        generation: Generation,
        uniforms: Uniforms,
    ) {
        if self.target.as_ref().is_none_or(|target| target.size != size) {
            self.target = Some(Target::new(device, size, &self.sampler));
        }
        let target = self.target.as_mut().expect("made above");
        if target.shown == Some(uniforms) {
            return;
        }
        let mesh = mesh::for_generation(generation);
        if self.geometry.as_ref().is_none_or(|m| m.generation != generation) {
            self.geometry = Some(Geometry::new(device, generation, &mesh));
        }
        let geometry = self.geometry.as_ref().expect("uploaded above");
        target.shown = Some(uniforms);
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let mut pass = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("stage"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &target.color,
                depth_slice: None,
                resolve_target: Some(&target.resolved),
                ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Clear(1.0), store: gpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.scene, &[]);
        pass.set_pipeline(&self.ground);
        pass.draw(0..4, 0..1);
        pass.set_pipeline(&self.solid);
        pass.set_vertex_buffer(0, geometry.vertices.slice(..));
        pass.set_index_buffer(geometry.indices.slice(..), gpu::IndexFormat::Uint32);
        // The instance picks the transform: right cup, left cup, right cushion, left, headband.
        pass.draw_indexed(mesh.cup, 0, 0..2);
        pass.draw_indexed(mesh.cushion, 0, 2..4);
        pass.draw_indexed(mesh.right, 0, 0..1);
        pass.draw_indexed(mesh.left, 0, 1..2);
        pass.draw_indexed(mesh.band, 0, 4..5);
        if uniforms.waves[2] > 0.0 {
            pass.set_pipeline(&self.waves);
            pass.draw(0..4, 0..RINGS * 2);
        }
    }

    fn paint_for(&mut self, device: &gpu::Device, format: gpu::TextureFormat) -> &gpu::RenderPipeline {
        let module = &self.composite;
        self.paint.entry(format).or_insert_with(|| {
            let layout = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
                label: Some("composite"),
                bind_group_layouts: &[Some(&image_layout(device))],
                immediate_size: 32,
            });
            let target = gpu::ColorTargetState {
                format,
                blend: Some(gpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: gpu::ColorWrites::ALL,
            };
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("composite"),
                layout: Some(&layout),
                vertex: gpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(gpu::FragmentState {
                    module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                primitive: gpu::PrimitiveState { topology: gpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        })
    }
}

impl Target {
    fn new(device: &gpu::Device, size: [u32; 2], sampler: &gpu::Sampler) -> Target {
        use gpu::TextureUsages as T;
        let resolved = device
            .create_texture(&texture("stage", size, COLOR, 1, T::RENDER_ATTACHMENT | T::TEXTURE_BINDING))
            .create_view(&Default::default());
        Target {
            size,
            color: samples(device, size, COLOR),
            depth: samples(device, size, DEPTH),
            image: device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("stage"),
                layout: &image_layout(device),
                entries: &[
                    gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(&resolved) },
                    gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::Sampler(sampler) },
                ],
            }),
            resolved,
            shown: None,
        }
    }
}

fn texture(
    label: &'static str,
    [width, height]: [u32; 2],
    format: gpu::TextureFormat,
    sample_count: u32,
    usage: gpu::TextureUsages,
) -> gpu::TextureDescriptor<'static> {
    gpu::TextureDescriptor {
        label: Some(label),
        size: gpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count,
        dimension: gpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    }
}

/// The samples a frame resolves and forgets. Apple's GPUs can keep them on the chip for as long as
/// that takes, which saves 32 bytes of memory a pixel.
fn samples(device: &gpu::Device, size: [u32; 2], format: gpu::TextureFormat) -> gpu::TextureView {
    let description = texture("stage samples", size, format, SAMPLES, gpu::TextureUsages::RENDER_ATTACHMENT);
    let texture = on_chip(device, size, format)
        .map(|raw| device.texture_from_metal(raw, &description, Arc::new(())))
        .unwrap_or_else(|| device.create_texture(&description));
    texture.create_view(&Default::default())
}

/// A multisampled attachment without memory behind it. None on GPUs that can't.
fn on_chip(device: &gpu::Device, size: [u32; 2], format: gpu::TextureFormat) -> Option<Retained<metal::MTLTexture>> {
    let device = device.raw_metal_device();
    if !device.supports_family(metal::MTLGPUFamily::Apple1) {
        return None;
    }
    let description = metal::MTLTextureDescriptor::new();
    description.set_texture_type(metal::MTLTextureType::Type2DMultisample);
    description.set_pixel_format(match format {
        DEPTH => metal::MTLPixelFormat::Depth32Float,
        _ => metal::MTLPixelFormat::RGBA8Unorm,
    });
    description.set_usage(metal::MTLTextureUsage::RenderTarget);
    description.set_storage_mode(metal::MTLStorageMode::Memoryless);
    // SAFETY: the stage's size is at least 1 and within every GPU's limits, which all take 4 samples.
    unsafe {
        description.set_width(size[0] as usize);
        description.set_height(size[1] as usize);
        description.set_sample_count(SAMPLES as usize);
        device.new_texture_with_descriptor(&description)
    }
}

fn image_layout(device: &gpu::Device) -> gpu::BindGroupLayout {
    let entry = |binding, ty| gpu::BindGroupLayoutEntry { binding, visibility: gpu::ShaderStages::FRAGMENT, ty, count: None };
    device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
        label: Some("composite"),
        entries: &[
            entry(
                0,
                gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Float { filterable: true },
                    view_dimension: gpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(1, gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering)),
        ],
    })
}

/// Paints the stage; Rune draws everything else.
#[derive(Default)]
pub struct Stage {
    key: Option<DeviceKey>,
    /// Where the worker leaves the engine it built.
    built: Arc<Mutex<Option<Engine>>>,
    engine: Option<Engine>,
    animating: bool,
}

impl Compositor<State> for Stage {
    fn features(&self) -> gpu::Features {
        gpu::Features::IMMEDIATES
    }

    fn render(&mut self, f: &mut Frame<'_, State>) {
        if self.key != Some(f.device_key()) {
            self.key = Some(f.device_key());
            self.engine = None;
            self.built = Arc::default();
            match f.gpu_handle() {
                // A window builds the pipelines on a worker while Rune draws its first frames.
                Some(gpu) if !rune::is_headless() => {
                    let built = Arc::clone(&self.built);
                    std::thread::spawn(move || {
                        let engine = gpu.with(|device, _| Engine::new(device, gpu.key()));
                        if !gpu.is_lost() {
                            *built.lock().unwrap() = engine;
                        }
                    });
                }
                _ => self.engine = Some(Engine::new(f.device, f.device_key())),
            }
        }
        if let Some(engine) = self.built.lock().unwrap().take()
            && Some(engine.key) == self.key
        {
            self.engine = Some(engine);
        }
        let slot = f.rt.presented("stage").map(|(rect, _)| rect);
        let (Some(engine), Some([_, _, w, h])) = (self.engine.as_mut(), slot) else {
            // Frames keep coming until the engine lands.
            self.animating = self.engine.is_none();
            return f.draw_ui();
        };
        let state = &f.rt.state;
        self.animating = state.scene.animating();
        let scale = f.rt.env().scale;
        let pixels = [w, h].map(|side| ((side * scale).round() as u32).clamp(1, 8192));
        let uniforms = state.scene.uniforms(w / h.max(1.0), state.dark.get(), crate::ui::accent_linear());
        engine.draw_stage(f.device, f.queue, f.encoder, pixels, state.scene.generation, uniforms);

        let (device, clear) = (f.device, f.rt.clear_color());
        f.prepare_ui();
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark != STAGE {
                return;
            }
            let [x, y, w, h] = site.instance.rect;
            let place = [
                x - site.origin[0],
                y - site.origin[1],
                w,
                h,
                site.size[0] as f32,
                site.size[1] as f32,
                if site.srgb_blend { 1.0 } else { 0.0 },
                0.0,
            ];
            pass.set_pipeline(engine.paint_for(device, site.format));
            pass.set_bind_group(0, &engine.target.as_ref().expect("drawn above").image, &[]);
            pass.set_immediates(0, bytemuck::cast_slice(&place));
            pass.draw(0..4, 0..1);
        });
    }

    fn release_gpu(&mut self) {
        self.engine = None;
        self.key = None;
        self.built = Arc::default();
    }

    /// The window keeps what it shows, so the stage and the model can go until something moves.
    /// Both are back within the frame that needs them.
    fn trim_caches(&mut self, trim: CacheTrim) -> bool {
        let Some(engine) = self.engine.as_mut().filter(|_| trim != CacheTrim::Active) else { return false };
        let had = engine.target.is_some() || engine.geometry.is_some();
        (engine.target, engine.geometry) = (None, None);
        had
    }

    fn animating(&self) -> bool {
        self.animating
    }
}
