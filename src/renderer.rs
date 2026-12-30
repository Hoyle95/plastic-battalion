use crate::log;
use crate::camera::{Camera, FOV};
use crate::gpu::{Arena, Buffer, Gpu, Image, ImageInfo, Result, vk_error};
use crate::battle::Battle;
use crate::effects::{Effects, FIXTURES, MAX_PIECES, MAX_SPARKS, Spark};
use crate::scene::{BUILDING, FIGURES, FIRST_FIGURE, FLAG, HOSE, Instance, MESHES, ROOM, SOLDIERS, Scene};
use crate::panel::{MAX_QUADS, Screen};
use ui::Quad;
use ash::vk::{self, Format, ImageLayout as Layout, ImageUsageFlags as Usage};
use kit::math::{Mat4, Vec3, vec3};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

const RINGS: usize = 64;
const FRAMES: usize = 2;
const MAX_UNITS: usize = sim::MAX_UNITS;
const MAX_PROPS: usize = 64;
const LEVELS: usize = 4;
const BUCKETS: usize = FIGURES * LEVELS * 2;
const LISTS: u64 = 16384;
const SHADOW_SIZE: u32 = 2048;
const FAMILIES: usize = 5;
const MAKERS: usize = 8;
const STACK: usize = 8 << 20;
const STEP: f32 = 1.2;
const WOOD_SIZE: u32 = 2048;
const WOOD_LEVELS: u32 = 12;
const PATIENCE: u64 = 100_000_000;
const NEAR: f32 = 0.5;
const NEARBY: f32 = 200.0;
const SOFT: f32 = 0.0022;
const SOFTEST: f32 = 0.009;
const HDR_FORMAT: Format = Format::A2B10G10R10_UNORM_PACK32;
const DEPTH_FORMAT: Format = Format::D32_SFLOAT;
const SHADOW_FORMAT: Format = Format::D32_SFLOAT;
pub const PASSES: [&str; 7] = ["sort", "shadow", "depth", "contact", "scene", "glow", "final"];

mod slot {
    pub const WOOD_COLOR: u32 = 0;
    pub const SHADOW: u32 = 2;
    pub const DEPTH: u32 = 3;
    pub const AO_RAW: u32 = 4;
    pub const AO: u32 = 5;
    pub const HDR: u32 = 6;
    pub const HALF: u32 = 7;
    pub const BLOOM: u32 = 9;
    pub const BLOOM_LEVELS: u32 = 5;
    pub const FONT: u32 = 14;
    pub const PICTURES: u32 = 15;
    pub const ROOM_SHARP: u32 = 16;
    pub const ROOM_HALF: u32 = 17;
    pub const ROOM: u32 = 18;
    pub const SMOKE_RAW: u32 = 19;
    pub const SMOKE: u32 = 20;
}

const BONES: usize = 10;

#[repr(C)]
#[derive(Clone, Copy)]
struct Globals {
    bones: u64,
    poses: u64,
    haze: u64,
    haze_size: [u32; 2],
    view_projection: Mat4,
    sun_projection: Mat4,
    eye: Vec3,
    near: f32,
    right: Vec3,
    time: f32,
    up: Vec3,
    drift: f32,
    forward: Vec3,
    pad_forward: f32,
    sun_direction: Vec3,
    sun_texel: f32,
    sun_color: Vec3,
    sun_range: f32,
    resolution: [f32; 2],
    half_resolution: [f32; 2],
    irradiance: [[f32; 4]; 9],
    tints: [[f32; 4]; sim::ARMIES],
    tick_blend: f32,
    unit_count: u32,
    prop_count: u32,
    side_slope: f32,
    up_slope: f32,
    shadow_reach: f32,
    marker: [f32; 2],
    marker_age: f32,
    marker_kind: f32,
    quality: u32,
    shadow_part: f32,
    chosen: [[f32; 4]; RINGS],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Push {
    globals: u64,
    vertices: u64,
    instances: u64,
    list: u64,
    center: Vec3,
    extent: f32,
    source: u32,
    target: u32,
    size: [f32; 2],
}

struct Lod {
    vertices: u64,
    index_offset: u64,
    index_count: u32,
}

struct Mesh {
    center: Vec3,
    extent: f32,
    lods: Vec<Lod>,
}

struct Frame {
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    acquired: vk::Semaphore,
    queries: vk::QueryPool,
    timed: bool,
    globals: Buffer,
    haze: Buffer,
    units: Buffer,
    counts: Buffer,
    version: u64,
    pieces: Buffer,
    pieces_version: u64,
    fixtures: usize,
    sparks: Buffer,
    quads: Buffer,
}

struct Pipelines {
    layout: vk::PipelineLayout,
    cull: vk::Pipeline,
    shadow: [vk::Pipeline; FAMILIES],
    depth: [vk::Pipeline; FAMILIES],
    scene: [vk::Pipeline; FAMILIES],
    room: vk::Pipeline,
    room_blur: vk::Pipeline,
    smoke: vk::Pipeline,
    smoke_blur: vk::Pipeline,
    smoke_over: vk::Pipeline,
    sky: vk::Pipeline,
    ring: vk::Pipeline,
    spark: vk::Pipeline,
    last: vk::Pipeline,
    ui: vk::Pipeline,
    wood: vk::Pipeline,
    ao: vk::Pipeline,
    ao_blur: vk::Pipeline,
    halve: vk::Pipeline,
    bloom_down: vk::Pipeline,
    bloom_up: vk::Pipeline,
}

struct Targets {
    width: u32,
    height: u32,
    depth_ms: Image,
    depth: Image,
    color_ms: Image,
    color: Image,
    ao_raw: Image,
    ao: Image,
    half: Image,
    bloom: Image,
    room_depth: Image,
    room_ms: Image,
    room_sharp: Image,
    room_half: Image,
    room: Image,
    smoke_raw: Image,
    smoke: Image,
}

struct Swapchain {
    raw: vk::SwapchainKHR,
    images: Vec<Image>,
    done: Vec<vk::Semaphore>,
}

struct Chain {
    raw: vk::SwapchainKHR,
    asked: (u32, u32),
    extent: vk::Extent2D,
}

fn chain(gpu: &Gpu, vsync: bool, (width, height): (u32, u32), old: vk::SwapchainKHR) -> Result<Option<Chain>> {
    log::note(&format!("Picture size {width}x{height}"));
    unsafe {
        let caps = gpu.surfaces.get_physical_device_surface_capabilities(gpu.physical, gpu.surface).map_err(vk_error)?;
        let modes = gpu.surfaces.get_physical_device_surface_present_modes(gpu.physical, gpu.surface).map_err(vk_error)?;
        let fast = [vk::PresentModeKHR::IMMEDIATE, vk::PresentModeKHR::MAILBOX].into_iter().find(|m| modes.contains(m));
        let mode = if vsync { vk::PresentModeKHR::FIFO } else { fast.unwrap_or(vk::PresentModeKHR::FIFO) };
        log::note(&format!("Showing pictures in way {}, choices {:?}", mode.as_raw(), modes.iter().map(|m| m.as_raw()).collect::<Vec<_>>()));
        let extent = if caps.current_extent.width != u32::MAX { caps.current_extent } else {
            vk::Extent2D {
                width: width.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                height: height.clamp(caps.min_image_extent.height, caps.max_image_extent.height),
            }
        };
        if extent.width == 0 || extent.height == 0 {
            return Ok(None);
        }
        let most = if caps.max_image_count == 0 { u32::MAX } else { caps.max_image_count };
        let format = screen_format(gpu)?;
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(gpu.surface)
            .min_image_count((caps.min_image_count + 1).max(3).min(most))
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(Usage::COLOR_ATTACHMENT | (caps.supported_usage_flags & Usage::TRANSFER_SRC))
            .pre_transform(caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(mode)
            .clipped(true)
            .old_swapchain(old);
        let raw = gpu.swapchains.create_swapchain(&info, None).map_err(vk_error)?;
        Ok(Some(Chain { raw, asked: (width, height), extent }))
    }
}

fn models() -> (Vec<u8>, Vec<Mesh>) {
    let mut data: Vec<u8> = Vec::new();
    let mut meshes = Vec::new();
    for file in MESHES {
        let mesh = kit::mesh::read(file);
        let mut lods = Vec::new();
        for lod in &mesh.lods {
            let vertices = data.len() as u64;
            data.extend(lod.vertices);
            let index_offset = data.len() as u64;
            data.extend(lod.indices);
            data.resize(data.len().next_multiple_of(4), 0);
            lods.push(Lod { vertices, index_offset, index_count: lod.index_count });
        }
        meshes.push(Mesh { center: mesh.center, extent: mesh.extent, lods });
    }
    data.resize(data.len().next_multiple_of(16), 0);
    (data, meshes)
}

pub struct Stats {
    pub passes: [f32; 7],
    pub gpu: f32,
    pub triangles: u64,
    pub units: usize,
    pub video_memory: u64,
}

pub struct Renderer {
    frames: Vec<Frame>,
    frame: usize,
    fixed: Arena,
    sized: Arena,
    meshes: Vec<Mesh>,
    geometry: Buffer,
    irradiance: [[f32; 4]; 9],
    shadow: Image,
    samplers: [vk::Sampler; 4],
    set_layout: vk::DescriptorSetLayout,
    set_pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    pipelines: Pipelines,
    targets: Option<Targets>,
    swapchain: Option<Swapchain>,
    early: Option<Chain>,
    vsync: bool,
    pub quality: u32,
    samples: vk::SampleCountFlags,
    reach: f32,
    stale: bool,
    asked: (u32, u32),
    failed: Option<String>,
    pub unsaved: Option<String>,
    instances: Buffer,
    bones: Buffer,
    poses: u64,
    draws: Buffer,
    template: Vec<vk::DrawIndexedIndirectCommand>,
    pub stats: Stats,
    letters: [f32; 4],
    pictures: (Arena, [u32; 2]),
    gpu: Gpu,
}

fn bytes<T>(v: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v as *const T as *const u8, size_of::<T>()) }
}

fn half(v: u32) -> u32 {
    v.div_ceil(2).max(1)
}

macro_rules! spirv {
    ($name:literal) => {
        include_bytes!(concat!("../assets/shaders/", $name, ".spv"))
    };
}

struct Raster<'a> {
    family: u32,
    vertex: &'a [u8],
    fragment: Option<&'a [u8]>,
    color: Option<Format>,
    depth: Option<Format>,
    samples: vk::SampleCountFlags,
    compare: vk::CompareOp,
    write: bool,
    bias: bool,
    blend: bool,
    cull: vk::CullModeFlags,
}

fn raster(gpu: &Gpu, layout: vk::PipelineLayout, name: &str, r: &Raster) -> Result<vk::Pipeline> {
    unsafe {
        log::note(&format!("Making {name}"));
        let vertex = gpu.shader(r.vertex)?;
        let fragment = r.fragment.map(|f| gpu.shader(f)).transpose()?;
        let entry = [vk::SpecializationMapEntry { constant_id: 0, offset: 0, size: 4 }];
        let family = r.family.to_le_bytes();
        let fixed = vk::SpecializationInfo::default().map_entries(&entry).data(&family);
        let mut stages = vec![vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vertex).name(c"main").specialization_info(&fixed)];
        if let Some(f) = fragment {
            stages.push(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(f).name(c"main").specialization_info(&fixed));
        }
        let input = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let mut solid = vk::PipelineRasterizationStateCreateInfo::default()
            .cull_mode(r.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        if r.bias {
            solid = solid.depth_bias_enable(true).depth_bias_constant_factor(1.0).depth_bias_slope_factor(1.6);
        }
        let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(r.samples);
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(r.depth.is_some())
            .depth_write_enable(r.write)
            .depth_compare_op(r.compare);
        let mut attachment = vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA);
        if r.blend {
            attachment = attachment
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA);
        }
        let attachments = [attachment];
        let formats = [r.color.unwrap_or_default()];
        let count = r.color.is_some() as usize;
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments[..count]);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&formats[..count])
            .depth_attachment_format(r.depth.unwrap_or_default());
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&solid)
            .multisample_state(&samples)
            .depth_stencil_state(&depth)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let made = gpu.device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None).map_err(|e| vk_error(e.1));
        gpu.device.destroy_shader_module(vertex, None);
        if let Some(f) = fragment {
            gpu.device.destroy_shader_module(f, None);
        }
        Ok(made?[0])
    }
}

enum Recipe<'a> {
    Raster(Raster<'a>),
    Compute(&'a [u8]),
}

fn families<'a>(name: &'a str, r: &Raster<'a>) -> [(&'a str, Recipe<'a>); FAMILIES] {
    std::array::from_fn(|n| (name, Recipe::Raster(Raster { family: n as u32, ..*r })))
}

fn make(gpu: &Gpu, layout: vk::PipelineLayout, recipes: &[(&str, Recipe)]) -> Result<Vec<vk::Pipeline>> {
    let made: Vec<OnceLock<Result<vk::Pipeline>>> = recipes.iter().map(|_| OnceLock::new()).collect();
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some((n, (name, recipe))) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|n| Some((n, recipes.get(n)?))) {
            let _ = made[n].set(match recipe {
                Recipe::Raster(r) => raster(gpu, layout, name, r),
                Recipe::Compute(code) => compute(gpu, layout, name, code),
            });
        }
    };
    let makers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MAKERS);
    std::thread::scope(|s| {
        for n in 1..makers {
            let _ = std::thread::Builder::new().name(format!("shaders {n}")).stack_size(STACK).spawn_scoped(s, work);
        }
        work();
    });
    let made: Vec<_> = made.into_iter().map(|m| m.into_inner().unwrap_or(Err("A shader could not be made".into()))).collect();
    if let Some(trouble) = made.iter().find_map(|m| m.as_ref().err().cloned()) {
        made.into_iter().flatten().for_each(|p| unsafe { gpu.device.destroy_pipeline(p, None) });
        return Err(trouble);
    }
    made.into_iter().collect()
}

fn family(figure: usize) -> usize {
    let figure = figure as u32;
    if figure < 7 || matches!(figure, 68 | 92) {
        3
    } else if (BUILDING..FLAG).contains(&figure) || figure == HOSE || (60..64).contains(&figure) || matches!(figure, 73 | 74 | 89 | 90) {
        0
    } else {
        4
    }
}

fn compute(gpu: &Gpu, layout: vk::PipelineLayout, name: &str, code: &[u8]) -> Result<vk::Pipeline> {
    unsafe {
        log::note(&format!("Making {name}"));
        let module = gpu.shader(code)?;
        let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
        let info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout);
        let made = gpu.device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None).map_err(|e| vk_error(e.1));
        gpu.device.destroy_shader_module(module, None);
        Ok(made?[0])
    }
}

impl Pipelines {
    fn new(gpu: &Gpu, set: vk::DescriptorSetLayout, screen: Format, samples: vk::SampleCountFlags) -> Result<Pipelines> {
        let sets = [set];
        let ranges = [vk::PushConstantRange { stage_flags: vk::ShaderStageFlags::ALL, offset: 0, size: size_of::<Push>() as u32 }];
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&ranges);
        let layout = unsafe { gpu.device.create_pipeline_layout(&info, None) }.map_err(vk_error)?;
        let shadow = Raster {
            family: 0,
            vertex: spirv!("shadow"),
            fragment: None,
            color: None,
            depth: Some(SHADOW_FORMAT),
            samples: vk::SampleCountFlags::TYPE_1,
            compare: vk::CompareOp::LESS_OR_EQUAL,
            write: true,
            bias: true,
            blend: false,
            cull: vk::CullModeFlags::NONE,
        };
        let depth = Raster {
            vertex: spirv!("depth"),
            depth: Some(DEPTH_FORMAT),
            samples,
            compare: vk::CompareOp::GREATER,
            bias: false,
            cull: vk::CullModeFlags::BACK,
            ..shadow
        };
        let scene = Raster {
            vertex: spirv!("scene_vs"),
            fragment: Some(spirv!("scene_fs")),
            color: Some(HDR_FORMAT),
            compare: vk::CompareOp::EQUAL,
            write: false,
            ..depth
        };
        let room = Raster { vertex: spirv!("room_vs"), fragment: Some(spirv!("room_fs")), compare: vk::CompareOp::GREATER, write: true, ..scene };
        let sky = Raster { vertex: spirv!("screen_vs"), fragment: Some(spirv!("sky_fs")), cull: vk::CullModeFlags::NONE, ..scene };
        let smoke = Raster { fragment: Some(spirv!("smoke_fs")), compare: vk::CompareOp::ALWAYS, blend: true, ..sky };
        let ring = Raster {
            vertex: spirv!("ring_vs"),
            fragment: Some(spirv!("ring_fs")),
            compare: vk::CompareOp::GREATER,
            blend: true,
            cull: vk::CullModeFlags::NONE,
            ..scene
        };
        let spark = Raster { vertex: spirv!("spark_vs"), fragment: Some(spirv!("spark_fs")), ..ring };
        let last = Raster { fragment: Some(spirv!("final_fs")), color: Some(screen), depth: None, samples: vk::SampleCountFlags::TYPE_1, ..sky };
        let ui = Raster { vertex: spirv!("ui_vs"), fragment: Some(spirv!("ui_fs")), blend: true, ..last };
        let mut recipes = Vec::new();
        recipes.extend(families("scene", &scene));
        recipes.extend(families("shadow", &shadow));
        recipes.extend(families("depth", &depth));
        recipes.extend([("room", room), ("smoke_over", smoke), ("sky", sky), ("ring", ring), ("spark", spark), ("last", last), ("ui", ui)].map(|(name, r)| (name, Recipe::Raster(r))));
        recipes.extend([
            ("cull", spirv!("cull") as &[u8]),
            ("wood", spirv!("wood")),
            ("ao", spirv!("ao")),
            ("ao_blur", spirv!("ao_blur")),
            ("halve", spirv!("halve")),
            ("room_blur", spirv!("room_blur")),
            ("smoke", spirv!("smoke")),
            ("smoke_blur", spirv!("smoke_blur")),
            ("bloom_down", spirv!("bloom_down")),
            ("bloom_up", spirv!("bloom_up")),
        ].map(|(name, code)| (name, Recipe::Compute(code))));
        let made = make(gpu, layout, &recipes).inspect_err(|_| unsafe { gpu.device.destroy_pipeline_layout(layout, None) })?;
        let one = |name: &str| made[recipes.iter().position(|r| r.0 == name).unwrap()];
        let five = |name: &str| {
            let first = recipes.iter().position(|r| r.0 == name).unwrap();
            std::array::from_fn(|n| made[first + n])
        };
        Ok(Pipelines {
            layout,
            cull: one("cull"),
            shadow: five("shadow"),
            depth: five("depth"),
            scene: five("scene"),
            room: one("room"),
            room_blur: one("room_blur"),
            smoke: one("smoke"),
            smoke_blur: one("smoke_blur"),
            smoke_over: one("smoke_over"),
            sky: one("sky"),
            ring: one("ring"),
            spark: one("spark"),
            last: one("last"),
            ui: one("ui"),
            wood: one("wood"),
            ao: one("ao"),
            ao_blur: one("ao_blur"),
            halve: one("halve"),
            bloom_down: one("bloom_down"),
            bloom_up: one("bloom_up"),
        })
    }

    fn all(&self) -> impl Iterator<Item = vk::Pipeline> {
        let single = [self.cull, self.room, self.room_blur, self.smoke, self.smoke_blur, self.smoke_over, self.sky, self.ring, self.spark, self.last, self.ui, self.wood, self.ao, self.ao_blur, self.halve, self.bloom_down, self.bloom_up];
        single.into_iter().chain(self.shadow).chain(self.depth).chain(self.scene)
    }
}

fn write_slot(gpu: &Gpu, set: vk::DescriptorSet, binding: u32, slot: u32, view: vk::ImageView, layout: Layout) {
    let info = [vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: view, image_layout: layout }];
    let kind = if binding == 2 { vk::DescriptorType::STORAGE_IMAGE } else { vk::DescriptorType::SAMPLED_IMAGE };
    let write = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(binding).dst_array_element(slot).descriptor_type(kind).image_info(&info);
    unsafe { gpu.device.update_descriptor_sets(&[write], &[]) };
}

fn target(width: u32, height: u32, format: Format, usage: Usage, samples: vk::SampleCountFlags) -> ImageInfo {
    ImageInfo { width, height, format, usage, samples, levels: 1, cube: false }
}

impl Renderer {
    pub fn new(gpu: Gpu, font: &ui::font::Font, vsync: bool, quality: u32, size: Option<(u32, u32)>) -> Result<Renderer> {
        unsafe {
            let mut fixed = Arena::default();
            let one = vk::SampleCountFlags::TYPE_1;

            let sampler = |filter, address, anisotropy: f32, compare: bool| {
                let info = vk::SamplerCreateInfo::default()
                    .mag_filter(filter)
                    .min_filter(filter)
                    .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                    .address_mode_u(address)
                    .address_mode_v(address)
                    .address_mode_w(address)
                    .anisotropy_enable(anisotropy > 1.0)
                    .max_anisotropy(anisotropy)
                    .compare_enable(compare)
                    .compare_op(vk::CompareOp::LESS_OR_EQUAL)
                    .max_lod(vk::LOD_CLAMP_NONE);
                gpu.device.create_sampler(&info, None).map_err(vk_error)
            };
            let (clamp, repeat) = (vk::SamplerAddressMode::CLAMP_TO_EDGE, vk::SamplerAddressMode::REPEAT);
            let samplers = [
                sampler(vk::Filter::LINEAR, clamp, 1.0, false)?,
                sampler(vk::Filter::LINEAR, repeat, 8.0, false)?,
                sampler(vk::Filter::LINEAR, clamp, 1.0, true)?,
                sampler(vk::Filter::NEAREST, clamp, 1.0, false)?,
            ];

            let kinds = [
                (vk::DescriptorType::SAMPLED_IMAGE, 32),
                (vk::DescriptorType::SAMPLED_IMAGE, 1),
                (vk::DescriptorType::STORAGE_IMAGE, 32),
                (vk::DescriptorType::SAMPLER, 1),
                (vk::DescriptorType::SAMPLER, 1),
                (vk::DescriptorType::SAMPLER, 1),
                (vk::DescriptorType::SAMPLER, 1),
            ];
            let bindings: Vec<_> = kinds.iter().enumerate().map(|(i, (kind, count))| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i as u32)
                    .descriptor_type(*kind)
                    .descriptor_count(*count)
                    .stage_flags(vk::ShaderStageFlags::ALL)
            }).collect();
            let partial = [vk::DescriptorBindingFlags::PARTIALLY_BOUND; 7];
            let mut flags = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&partial);
            let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings).push_next(&mut flags);
            let set_layout = gpu.device.create_descriptor_set_layout(&info, None).map_err(vk_error)?;
            let sizes = kinds.map(|(ty, descriptor_count)| vk::DescriptorPoolSize { ty, descriptor_count });
            let info = vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes);
            let set_pool = gpu.device.create_descriptor_pool(&info, None).map_err(vk_error)?;
            let layouts = [set_layout];
            let info = vk::DescriptorSetAllocateInfo::default().descriptor_pool(set_pool).set_layouts(&layouts);
            let set = gpu.device.allocate_descriptor_sets(&info).map_err(vk_error)?[0];
            for (i, s) in samplers.iter().enumerate() {
                let info = [vk::DescriptorImageInfo { sampler: *s, ..Default::default() }];
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(3 + i as u32)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .image_info(&info);
                gpu.device.update_descriptor_sets(&[write], &[]);
            }

            let mut frames = Vec::new();
            for _ in 0..FRAMES {
                let pool = gpu.device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family), None).map_err(vk_error)?;
                let info = vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1);
                let signaled = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
                let queries = vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(PASSES.len() as u32 + 1);
                let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
                frames.push(Frame {
                    pool,
                    cmd: gpu.device.allocate_command_buffers(&info).map_err(vk_error)?[0],
                    fence: gpu.device.create_fence(&signaled, None).map_err(vk_error)?,
                    acquired: gpu.device.create_semaphore(&Default::default(), None).map_err(vk_error)?,
                    queries: gpu.device.create_query_pool(&queries, None).map_err(vk_error)?,
                    timed: false,
                    globals: gpu.buffer(&mut fixed, size_of::<Globals>() as u64, storage, true)?,
                    haze: gpu.buffer(&mut fixed, (sim::SIGHT_X * sim::SIGHT_Z * 8) as u64, storage, true)?,
                    units: gpu.buffer(&mut fixed, (MAX_UNITS * size_of::<sim::UnitView>()) as u64, storage, true)?,
                    counts: gpu.buffer(&mut fixed, (BUCKETS * 20) as u64, vk::BufferUsageFlags::TRANSFER_DST, true)?,
                    version: u64::MAX,
                    pieces: gpu.buffer(&mut fixed, ((FIXTURES + MAX_PIECES) * size_of::<Instance>()) as u64, storage, true)?,
                    pieces_version: u64::MAX,
                    fixtures: FIXTURES,
                    sparks: gpu.buffer(&mut fixed, (MAX_SPARKS * size_of::<Spark>()) as u64, storage, true)?,
                    quads: gpu.buffer(&mut fixed, (MAX_QUADS * size_of::<Quad>()) as u64, storage, true)?,
                });
            }

            let sampled = Usage::SAMPLED | Usage::TRANSFER_DST;
            let shadow = gpu.image(&mut fixed, &target(SHADOW_SIZE, SHADOW_SIZE, SHADOW_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT | Usage::SAMPLED, one))?;
            let wood_usage = sampled | Usage::STORAGE | Usage::TRANSFER_SRC;
            let wood_info = ImageInfo { levels: WOOD_LEVELS, ..target(WOOD_SIZE, WOOD_SIZE, Format::R8G8B8A8_UNORM, wood_usage, one) };
            let wood = [gpu.image(&mut fixed, &wood_info)?, gpu.image(&mut fixed, &wood_info)?];
            let light_format = Format::E5B9G9R9_UFLOAT_PACK32;
            let lit = gpu.image(&mut fixed, &ImageInfo { levels: 7, cube: true, ..target(128, 128, light_format, sampled, one) })?;
            let letters = gpu.image(&mut fixed, &target(font.size[0], font.size[1], Format::R8_UNORM, sampled, one))?;

            let samples = fineness(&gpu, quality);
            let format = screen_format(&gpu)?.format;
            let (pipelines, read, early) = std::thread::scope(|s| {
                let pipelines = s.spawn(|| Pipelines::new(&gpu, set_layout, format, samples));
                let read = s.spawn(models);
                let early = size.map_or(Ok(None), |size| chain(&gpu, vsync, size, vk::SwapchainKHR::null()));
                (pipelines.join(), read.join(), early)
            });
            let pipelines = pipelines.unwrap_or(Err("The shaders could not be made".into()))?;
            let (mut data, mut meshes) = read.map_err(|_| "The models could not be read")?;
            let early = early?;
            let ready = Layout::SHADER_READ_ONLY_OPTIMAL;
            write_slot(&gpu, set, 0, slot::SHADOW, shadow.view, ready);
            write_slot(&gpu, set, 0, slot::FONT, letters.view, ready);
            write_slot(&gpu, set, 1, 0, lit.view, ready);
            for (i, image) in wood.iter().enumerate() {
                let level = gpu.view(&mut fixed, image, wood_info.format, false, 0, 1)?;
                write_slot(&gpu, set, 0, slot::WOOD_COLOR + i as u32, image.view, ready);
                write_slot(&gpu, set, 2, slot::WOOD_COLOR + i as u32, level, Layout::GENERAL);
            }

            let poses_at = data.len() as u64;
            data.extend(include_bytes!("../assets/poses.bin"));
            let geometry_size = data.len() as u64;
            let light: &[u8] = include_bytes!("../assets/room.bin");
            let mut irradiance = [[0f32; 4]; 9];
            for (i, v) in irradiance.iter_mut().flatten().enumerate() {
                *v = f32::from_le_bytes(light[i * 4..i * 4 + 4].try_into().unwrap());
            }
            data.extend(&light[144..]);
            let letters_at = data.len() as u64;
            data.extend(font.pixels);
            use vk::BufferUsageFlags as B;
            let geometry = gpu.buffer(&mut fixed, geometry_size, B::STORAGE_BUFFER | B::INDEX_BUFFER | B::TRANSFER_DST, false)?;
            for lod in meshes.iter_mut().flat_map(|m| &mut m.lods) {
                lod.vertices += geometry.address;
            }
            let instances = gpu.buffer(&mut fixed, ((MAX_PROPS + MAX_UNITS + FIXTURES + MAX_PIECES) * size_of::<Instance>()) as u64, B::STORAGE_BUFFER | B::TRANSFER_DST, false)?;
            let bones = gpu.buffer(&mut fixed, (MAX_UNITS * BONES * 32) as u64, B::STORAGE_BUFFER, false)?;
            let draws_use = B::STORAGE_BUFFER | B::INDIRECT_BUFFER | B::TRANSFER_DST | B::TRANSFER_SRC;
            let draws = gpu.buffer(&mut fixed, LISTS + (BUCKETS * MAX_UNITS * 4) as u64, draws_use, false)?;
            let template = (0..BUCKETS).map(|b| {
                let mesh = &meshes[FIRST_FIGURE + b / LEVELS % FIGURES];
                let lod = &mesh.lods[b % LEVELS];
                vk::DrawIndexedIndirectCommand { index_count: lod.index_count, first_index: (lod.index_offset / 2) as u32, ..Default::default() }
            }).collect();
            let mut staging_arena = Arena::default();
            let staging = gpu.buffer(&mut staging_arena, data.len() as u64, B::TRANSFER_SRC, true)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), staging.mapped, data.len());

            let cmd = frames[0].cmd;
            let begin = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
            gpu.device.begin_command_buffer(cmd, &begin).map_err(vk_error)?;
            gpu.device.cmd_copy_buffer(cmd, staging.raw, geometry.raw, &[vk::BufferCopy { src_offset: 0, dst_offset: 0, size: geometry_size }]);
            let to_copy = Layout::TRANSFER_DST_OPTIMAL;
            gpu.barrier(cmd, &[(lit, Layout::UNDEFINED, to_copy), (letters, Layout::UNDEFINED, to_copy)]);
            let mut offset = geometry_size;
            for (size, level) in (0..7).map(|l| (128u32 >> l, l)) {
                let region = vk::BufferImageCopy {
                    buffer_offset: offset,
                    image_subresource: layers(level, 6),
                    image_extent: vk::Extent3D { width: size, height: size, depth: 1 },
                    ..Default::default()
                };
                gpu.device.cmd_copy_buffer_to_image(cmd, staging.raw, lit.raw, to_copy, &[region]);
                offset += size as u64 * size as u64 * 24;
            }
            let region = vk::BufferImageCopy {
                buffer_offset: letters_at,
                image_subresource: layers(0, 1),
                image_extent: vk::Extent3D { width: font.size[0], height: font.size[1], depth: 1 },
                ..Default::default()
            };
            gpu.device.cmd_copy_buffer_to_image(cmd, staging.raw, letters.raw, to_copy, &[region]);
            gpu.barrier(cmd, &[(lit, to_copy, ready), (letters, to_copy, ready)]);

            gpu.barrier(cmd, &[(wood[0], Layout::UNDEFINED, Layout::GENERAL), (wood[1], Layout::UNDEFINED, Layout::GENERAL)]);
            gpu.device.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::COMPUTE, pipelines.layout, 0, &[set], &[]);
            gpu.device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, pipelines.wood);
            let push = Push { target: slot::WOOD_COLOR, size: [WOOD_SIZE as f32; 2], ..Default::default() };
            gpu.device.cmd_push_constants(cmd, pipelines.layout, vk::ShaderStageFlags::ALL, 0, bytes(&push));
            gpu.device.cmd_dispatch(cmd, WOOD_SIZE / 8, WOOD_SIZE / 8, 1);
            for image in wood {
                shrink(&gpu, cmd, &image, WOOD_SIZE, WOOD_LEVELS);
            }
            gpu.device.end_command_buffer(cmd).map_err(vk_error)?;
            let buffers = [cmd];
            gpu.device.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&buffers)], vk::Fence::null()).map_err(vk_error)?;
            gpu.device.queue_wait_idle(gpu.queue).map_err(vk_error)?;
            staging_arena.free(&gpu);

            Ok(Renderer {
                frames,
                frame: 0,
                fixed,
                sized: Arena::default(),
                meshes,
                geometry,
                irradiance,
                shadow,
                samplers,
                set_layout,
                set_pool,
                set,
                pipelines,
                targets: None,
                swapchain: None,
                early,
                vsync,
                quality,
                samples,
                reach: 0.0,
                stale: true,
                asked: (0, 0),
                failed: None,
                unsaved: None,
                instances,
                bones,
                poses: geometry.address + poses_at,
                draws,
                template,
                stats: Stats { passes: [0.0; 7], gpu: 0.0, triangles: 0, units: 0, video_memory: 0 },
                letters: [font.size[0] as f32, font.size[1] as f32, font.em, font.reach],
                pictures: (Arena::default(), [1; 2]),
                gpu,
            })
        }
    }

    pub fn dress(&mut self, atlas: &ui::picture::Atlas) -> Result<()> {
        let mut arena = Arena::default();
        let mut staging = Arena::default();
        let made = self.hang(atlas, &mut arena, &mut staging);
        staging.free(&self.gpu);
        match made {
            Ok(view) => {
                write_slot(&self.gpu, self.set, 0, slot::PICTURES, view, Layout::SHADER_READ_ONLY_OPTIMAL);
                self.pictures.0.free(&self.gpu);
                self.pictures = (arena, atlas.size);
                Ok(())
            }
            Err(e) => {
                arena.free(&self.gpu);
                Err(e)
            }
        }
    }

    fn hang(&self, atlas: &ui::picture::Atlas, arena: &mut Arena, staging: &mut Arena) -> Result<vk::ImageView> {
        let (gpu, d) = (&self.gpu, &self.gpu.device);
        let [width, height] = atlas.size;
        let info = target(width, height, Format::R8G8B8A8_UNORM, Usage::SAMPLED | Usage::TRANSFER_DST, vk::SampleCountFlags::TYPE_1);
        let image = gpu.image(arena, &info)?;
        let buffer = gpu.buffer(staging, atlas.pixels.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, true)?;
        unsafe {
            d.device_wait_idle().map_err(vk_error)?;
            std::ptr::copy_nonoverlapping(atlas.pixels.as_ptr(), buffer.mapped, atlas.pixels.len());
            let frame = &self.frames[self.frame];
            d.reset_command_pool(frame.pool, vk::CommandPoolResetFlags::empty()).map_err(vk_error)?;
            d.begin_command_buffer(frame.cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(vk_error)?;
            let to_copy = Layout::TRANSFER_DST_OPTIMAL;
            gpu.barrier(frame.cmd, &[(image, Layout::UNDEFINED, to_copy)]);
            let region = vk::BufferImageCopy { image_subresource: layers(0, 1), image_extent: vk::Extent3D { width, height, depth: 1 }, ..Default::default() };
            d.cmd_copy_buffer_to_image(frame.cmd, buffer.raw, image.raw, to_copy, &[region]);
            gpu.barrier(frame.cmd, &[(image, to_copy, Layout::SHADER_READ_ONLY_OPTIMAL)]);
            d.end_command_buffer(frame.cmd).map_err(vk_error)?;
            let buffers = [frame.cmd];
            d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&buffers)], vk::Fence::null()).map_err(vk_error)?;
            d.queue_wait_idle(gpu.queue).map_err(vk_error)?;
        }
        Ok(image.view)
    }

    pub fn name(&self) -> &str {
        &self.gpu.name
    }

    pub fn vsync(&self) -> bool {
        self.vsync
    }

    pub fn set_vsync(&mut self, on: bool) {
        self.vsync = on;
        self.stale = true;
        if let Some(chain) = self.early.take() {
            unsafe { self.gpu.swapchains.destroy_swapchain(chain.raw, None) };
        }
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<bool> {
        unsafe {
            let gpu = &self.gpu;
            gpu.device.device_wait_idle().map_err(vk_error)?;
            let format = screen_format(gpu)?;
            let mut early = self.early.take();
            if let Some(c) = early.take_if(|c| c.asked != (width, height)) {
                gpu.swapchains.destroy_swapchain(c.raw, None);
            }
            let made = match early {
                Some(chain) => chain,
                None => {
                    let old = self.swapchain.as_ref().map_or(vk::SwapchainKHR::null(), |s| s.raw);
                    let made = chain(gpu, self.vsync, (width, height), old);
                    if let Ok(None) = made {
                        return Ok(false);
                    }
                    if let Some(old) = self.swapchain.take() {
                        drop_swapchain(gpu, &old);
                    }
                    self.targets = None;
                    self.sized.free(gpu);
                    let Some(made) = made? else { return Ok(false) };
                    made
                }
            };
            let (raw, extent) = (made.raw, made.extent);
            let chain = self.swapchain.insert(Swapchain { raw, images: Vec::new(), done: Vec::new() });
            for image in gpu.swapchains.get_swapchain_images(raw).map_err(vk_error)? {
                let mut image = Image { raw: image, view: vk::ImageView::null(), aspect: vk::ImageAspectFlags::COLOR };
                image.view = gpu.view(&mut self.sized, &image, format.format, false, 0, 1)?;
                chain.images.push(image);
                chain.done.push(gpu.device.create_semaphore(&Default::default(), None).map_err(vk_error)?);
            }

            let (w, h) = (extent.width, extent.height);
            let (hw, hh) = (half(w), half(h));
            let one = vk::SampleCountFlags::TYPE_1;
            let arena = &mut self.sized;
            let (storage, sampled) = (Usage::STORAGE | Usage::SAMPLED, Usage::SAMPLED);
            let transient = Usage::TRANSIENT_ATTACHMENT;
            let wide = Format::R16G16B16A16_SFLOAT;
            let bloom_info = ImageInfo { levels: slot::BLOOM_LEVELS, ..target(half(hw).max(16), half(hh).max(16), wide, storage, one) };
            let targets = Targets {
                width: w,
                height: h,
                color_ms: gpu.image(arena, &target(w, h, HDR_FORMAT, Usage::COLOR_ATTACHMENT | transient, self.samples))?,
                depth_ms: gpu.image(arena, &target(w, h, DEPTH_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT, self.samples))?,
                depth: gpu.image(arena, &target(w, h, DEPTH_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT | sampled, one))?,
                color: gpu.image(arena, &target(w, h, HDR_FORMAT, Usage::COLOR_ATTACHMENT | sampled, one))?,
                ao_raw: gpu.image(arena, &target(hw, hh, Format::R16G16_SFLOAT, storage, one))?,
                ao: gpu.image(arena, &target(hw, hh, Format::R16G16_SFLOAT, storage, one))?,
                half: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
                bloom: gpu.image(arena, &bloom_info)?,
                room_depth: gpu.image(arena, &target(hw, hh, DEPTH_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT | transient, self.samples))?,
                room_ms: gpu.image(arena, &target(hw, hh, HDR_FORMAT, Usage::COLOR_ATTACHMENT | transient, self.samples))?,
                room_sharp: gpu.image(arena, &target(hw, hh, HDR_FORMAT, Usage::COLOR_ATTACHMENT | sampled, one))?,
                room_half: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
                room: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
                smoke_raw: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
                smoke: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
            };
            let ready = Layout::SHADER_READ_ONLY_OPTIMAL;
            for (slot, image) in [(slot::DEPTH, targets.depth), (slot::HDR, targets.color), (slot::ROOM_SHARP, targets.room_sharp)] {
                write_slot(gpu, self.set, 0, slot, image.view, ready);
            }
            let both = [(slot::AO_RAW, targets.ao_raw), (slot::AO, targets.ao), (slot::HALF, targets.half), (slot::ROOM_HALF, targets.room_half), (slot::ROOM, targets.room), (slot::SMOKE_RAW, targets.smoke_raw), (slot::SMOKE, targets.smoke)];
            for (slot, image) in both {
                write_slot(gpu, self.set, 0, slot, image.view, ready);
                write_slot(gpu, self.set, 2, slot, image.view, Layout::GENERAL);
            }
            for level in 0..slot::BLOOM_LEVELS {
                let view = gpu.view(arena, &targets.bloom, wide, false, level, 1)?;
                write_slot(gpu, self.set, 0, slot::BLOOM + level, view, Layout::GENERAL);
                write_slot(gpu, self.set, 2, slot::BLOOM + level, view, Layout::GENERAL);
            }
            self.targets = Some(targets);
            self.stale = false;
            self.asked = (width, height);
            self.stats.video_memory = self.fixed.total() + self.sized.total() + self.pictures.0.total();
            Ok(true)
        }
    }

    pub fn fail(&mut self, trouble: String) {
        self.failed = Some(trouble);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, size: (u32, u32), scene: &Scene, battle: &Battle, effects: &Effects, camera: &Camera, marker: ([f32; 2], f32, bool), screen: &Screen, time: f32, capture: Option<&str>) -> Result<bool> {
        if let Some(trouble) = &self.failed {
            return Err(trouble.clone());
        }
        let drawn = self.paint(size, scene, battle, effects, camera, marker, screen, time, capture);
        self.failed = drawn.as_ref().err().cloned();
        drawn
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&mut self, size: (u32, u32), scene: &Scene, battle: &Battle, effects: &Effects, camera: &Camera, marker: ([f32; 2], f32, bool), screen: &Screen, time: f32, capture: Option<&str>) -> Result<bool> {
        let samples = fineness(&self.gpu, self.quality);
        if samples != self.samples {
            let fresh = Pipelines::new(&self.gpu, self.set_layout, screen_format(&self.gpu)?.format, samples)?;
            unsafe {
                self.gpu.device.device_wait_idle().map_err(vk_error)?;
                let old = std::mem::replace(&mut self.pipelines, fresh);
                for pipeline in old.all() {
                    self.gpu.device.destroy_pipeline(pipeline, None);
                }
                self.gpu.device.destroy_pipeline_layout(old.layout, None);
            }
            self.samples = samples;
            self.stale = true;
        }
        if (self.stale || self.targets.is_none() || self.asked != size) && !self.resize(size.0, size.1)? {
            return Ok(false);
        }
        let (Some(t), Some(chain)) = (&self.targets, &self.swapchain) else { return Ok(false) };
        let gpu = &self.gpu;
        let d = &gpu.device;
        let frame = &mut self.frames[self.frame];
        unsafe {
            d.wait_for_fences(&[frame.fence], true, u64::MAX).map_err(vk_error)?;
            if frame.timed {
                let mut ticks = [0u64; PASSES.len() + 1];
                if d.get_query_pool_results(frame.queries, 0, &mut ticks, vk::QueryResultFlags::TYPE_64).is_ok() {
                    let ms = |a: u64, b: u64| b.saturating_sub(a) as f32 * gpu.tick * 1e-6;
                    for (i, p) in self.stats.passes.iter_mut().enumerate() {
                        *p += (ms(ticks[i], ticks[i + 1]) - *p) * 0.08;
                    }
                    self.stats.gpu += (ms(ticks[0], ticks[PASSES.len()]) - self.stats.gpu) * 0.08;
                }
            }
            let index = match gpu.swapchains.acquire_next_image(chain.raw, PATIENCE, frame.acquired, vk::Fence::null()) {
                Ok((i, _)) => i as usize,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.stale = true;
                    return Ok(false);
                }
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(false),
                Err(e) => return Err(vk_error(e)),
            };
            d.reset_fences(&[frame.fence]).map_err(vk_error)?;

            let (w, h) = (t.width as f32, t.height as f32);
            let aspect = w / h;
            let (eye, forward) = (camera.eye(), camera.forward());
            let right = forward.cross(Vec3::UP).normalize();
            let up = right.cross(forward);
            let tan = (FOV * 0.5).tan();
            let sun = vec3(-0.85, 0.42, -0.31).normalize();
            let wanted = (camera.now.distance * 0.75 * aspect.max(1.0)).clamp(12.0, 175.0);
            if self.reach < wanted || self.reach > wanted * STEP * STEP {
                self.reach = STEP.powf((wanted.ln() / STEP.ln()).ceil() + 0.5).min(175.0).max(wanted);
            }
            let reach = self.reach;
            let side = if self.quality == 0 { SHADOW_SIZE / 2 } else { SHADOW_SIZE };
            let texel = reach * 2.0 / side as f32;
            let sun_right = (-sun).cross(Vec3::UP).normalize();
            let sun_up = sun_right.cross(-sun);
            let center = vec3(camera.now.focus.x, 0.0, camera.now.focus.z);
            let snap = |v: f32| (v / texel).round() * texel;
            let center = sun_right * snap(center.dot(sun_right)) + sun_up * snap(center.dot(sun_up));
            let range = 520.0;
            let globals = Globals {
                bones: self.bones.address,
                poses: self.poses,
                haze: frame.haze.address,
                haze_size: if battle.based { [sim::SIGHT_X as u32, sim::SIGHT_Z as u32] } else { [0; 2] },
                view_projection: Mat4::perspective(FOV, aspect, NEAR) * Mat4::view(eye, forward, Vec3::UP),
                sun_projection: Mat4::ortho(reach, range) * Mat4::view(center + sun * (range * 0.5), -sun, Vec3::UP),
                eye,
                near: NEAR,
                right: right * (tan * aspect),
                time: time % 60.0,
                up: up * tan,
                drift: time,
                forward,
                pad_forward: 0.0,
                sun_direction: sun,
                sun_texel: texel,
                sun_color: vec3(9.6, 7.3, 4.9),
                sun_range: range,
                resolution: [w, h],
                half_resolution: [half(t.width) as f32, half(t.height) as f32],
                irradiance: self.irradiance,
                tints: battle.tints.map(|t| [t.x, t.y, t.z, 1.0]),
                tick_blend: battle.blend(),
                unit_count: battle.units.len().min(MAX_UNITS) as u32,
                prop_count: scene.props.len() as u32,
                side_slope: tan * aspect,
                up_slope: tan,
                shadow_reach: reach,
                marker: marker.0,
                marker_age: marker.1,
                marker_kind: marker.2 as u32 as f32,
                quality: self.quality,
                shadow_part: side as f32 / SHADOW_SIZE as f32,
                chosen: std::array::from_fn(|n| effects.chosen.get(n).copied().unwrap_or_default()),
            };
            (frame.globals.mapped as *mut Globals).write(globals);
            for (n, map) in [&battle.haze, &battle.smoke].into_iter().enumerate() {
                let cells = sim::SIGHT_X * sim::SIGHT_Z;
                std::ptr::copy_nonoverlapping(map.as_ptr(), (frame.haze.mapped as *mut f32).add(n * cells), map.len().min(cells));
            }
            if frame.version != battle.version {
                std::ptr::copy_nonoverlapping(battle.units.as_ptr(), frame.units.mapped as *mut sim::UnitView, battle.units.len().min(MAX_UNITS));
                frame.version = battle.version;
            }
            if frame.pieces_version != effects.version {
                std::ptr::copy_nonoverlapping(effects.pieces.as_ptr(), (frame.pieces.mapped as *mut Instance).add(FIXTURES), effects.pieces.len().min(MAX_PIECES));
                frame.pieces_version = effects.version;
            }
            let fixtures = frame.pieces.mapped as *mut Instance;
            let used = effects.fixtures.len().min(FIXTURES);
            std::ptr::copy_nonoverlapping(effects.fixtures.as_ptr(), fixtures, used);
            std::ptr::write_bytes(fixtures.add(used), 0, frame.fixtures.saturating_sub(used));
            frame.fixtures = used;
            std::ptr::copy_nonoverlapping(effects.sparks.as_ptr(), frame.sparks.mapped as *mut Spark, effects.sparks.len().min(MAX_SPARKS));
            if frame.timed {
                let counts = std::slice::from_raw_parts(frame.counts.mapped as *const vk::DrawIndexedIndirectCommand, BUCKETS);
                let seen = &counts[..BUCKETS / 2];
                self.stats.units = seen[..SOLDIERS * LEVELS].iter().map(|c| c.instance_count as usize).sum();
                self.stats.triangles = seen.iter().map(|c| c.instance_count as u64 * c.index_count as u64 / 3).sum();
            }
            let mut quads = 0;
            for part in screen.quads() {
                let count = part.len().min(MAX_QUADS - quads);
                std::ptr::copy_nonoverlapping(part.as_ptr(), (frame.quads.mapped as *mut Quad).add(quads), count);
                quads += count;
            }
            let cmd = frame.cmd;
            d.reset_command_pool(frame.pool, vk::CommandPoolResetFlags::empty()).map_err(vk_error)?;
            d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(vk_error)?;
            d.cmd_reset_query_pool(cmd, frame.queries, 0, PASSES.len() as u32 + 1);
            for point in [vk::PipelineBindPoint::GRAPHICS, vk::PipelineBindPoint::COMPUTE] {
                d.cmd_bind_descriptor_sets(cmd, point, self.pipelines.layout, 0, &[self.set], &[]);
            }
            d.cmd_bind_index_buffer(cmd, self.geometry.raw, 0, vk::IndexType::UINT16);
            let stamp = |i: u32| d.cmd_write_timestamp2(cmd, vk::PipelineStageFlags2::ALL_COMMANDS, frame.queries, i);
            let base = Push { globals: frame.globals.address, instances: self.instances.address, ..Default::default() };
            let send = |p: &Push| d.cmd_push_constants(cmd, self.pipelines.layout, vk::ShaderStageFlags::ALL, 0, bytes(p));
            let bind = |p: vk::Pipeline| d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, p);
            let props = |skip: usize, set: &[vk::Pipeline; FAMILIES]| {
                for (i, (model, _)) in scene.props.iter().enumerate().skip(skip) {
                    if i < 2 {
                        bind(set[if i == 0 { 1 } else { 2 }]);
                    }
                    let mesh = &self.meshes[*model as usize];
                    let lod = &mesh.lods[0];
                    send(&Push { vertices: lod.vertices, center: mesh.center, extent: mesh.extent, ..base });
                    d.cmd_draw_indexed(cmd, lod.index_count, 1, (lod.index_offset / 2) as u32, 0, i as u32);
                }
            };
            let units = |shadow: bool, set: &[vk::Pipeline; FAMILIES]| {
                let start = if shadow { BUCKETS / 2 } else { 0 };
                let mut bound = FAMILIES;
                for b in start..start + BUCKETS / 2 {
                    let own = family(b / LEVELS % FIGURES);
                    if own != bound {
                        bind(set[own]);
                        bound = own;
                    }
                    let mesh = &self.meshes[FIRST_FIGURE + b / LEVELS % FIGURES];
                    let list = self.draws.address + LISTS + (b * MAX_UNITS * 4) as u64;
                    send(&Push { vertices: mesh.lods[b % LEVELS].vertices, center: mesh.center, extent: mesh.extent, source: 1, list, ..base });
                    d.cmd_draw_indexed_indirect(cmd, self.draws.raw, (b * 20) as u64, 1, 20);
                }
            };
            let memory = |src: (vk::PipelineStageFlags2, vk::AccessFlags2), dst: (vk::PipelineStageFlags2, vk::AccessFlags2)| {
                let barrier = [vk::MemoryBarrier2::default().src_stage_mask(src.0).src_access_mask(src.1).dst_stage_mask(dst.0).dst_access_mask(dst.1)];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&barrier));
            };
            let area = |w: u32, h: u32| {
                d.cmd_set_viewport(cmd, 0, &[vk::Viewport { x: 0.0, y: 0.0, width: w as f32, height: h as f32, min_depth: 0.0, max_depth: 1.0 }]);
                d.cmd_set_scissor(cmd, 0, &[vk::Rect2D { offset: Default::default(), extent: vk::Extent2D { width: w, height: h } }]);
            };
            let dispatch = |p: vk::Pipeline, source: u32, target: u32, w: u32, h: u32| {
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, p);
                send(&Push { source, target, size: [w as f32, h as f32], ..base });
                d.cmd_dispatch(cmd, w.div_ceil(8), h.div_ceil(8), 1);
            };
            let (none, ready, general) = (Layout::UNDEFINED, Layout::SHADER_READ_ONLY_OPTIMAL, Layout::GENERAL);
            let (color_out, depth_out) = (Layout::COLOR_ATTACHMENT_OPTIMAL, Layout::DEPTH_ATTACHMENT_OPTIMAL);

            stamp(0);
            {
                use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
                let readers = S::VERTEX_SHADER | S::FRAGMENT_SHADER | S::DRAW_INDIRECT | S::ALL_TRANSFER | S::COMPUTE_SHADER;
                memory((readers, A::SHADER_WRITE), (S::ALL_TRANSFER, A::TRANSFER_WRITE));
                let mut fixed_props = [std::mem::zeroed::<Instance>(); MAX_PROPS];
                let count = scene.props.len().min(MAX_PROPS);
                for (slot, (_, p)) in fixed_props.iter_mut().zip(&scene.props) {
                    *slot = *p;
                }
                d.cmd_update_buffer(cmd, self.instances.raw, 0, std::slice::from_raw_parts(fixed_props.as_ptr() as *const u8, count * size_of::<Instance>()));
                d.cmd_update_buffer(cmd, self.draws.raw, 0, std::slice::from_raw_parts(self.template.as_ptr() as *const u8, BUCKETS * 20));
                memory((S::ALL_TRANSFER, A::TRANSFER_WRITE), (S::COMPUTE_SHADER, A::SHADER_READ | A::SHADER_WRITE));
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipelines.cull);
                send(&Push { vertices: frame.units.address, list: self.draws.address, ..base });
                d.cmd_dispatch(cmd, globals.unit_count.div_ceil(64), 1, 1);
                let pieces = (FIXTURES + effects.pieces.len().min(MAX_PIECES)) as u32;
                if pieces > FIXTURES as u32 || !effects.fixtures.is_empty() {
                    send(&Push { vertices: frame.pieces.address, list: self.draws.address, source: 1, target: pieces, ..base });
                    d.cmd_dispatch(cmd, pieces.div_ceil(64), 1, 1);
                }
                let uses = S::VERTEX_SHADER | S::FRAGMENT_SHADER | S::DRAW_INDIRECT | S::ALL_TRANSFER;
                memory((S::COMPUTE_SHADER | S::ALL_TRANSFER, A::SHADER_WRITE | A::TRANSFER_WRITE), (uses, A::SHADER_READ | A::INDIRECT_COMMAND_READ | A::TRANSFER_READ));
                let copy = vk::BufferCopy { src_offset: 0, dst_offset: 0, size: (BUCKETS * 20) as u64 };
                d.cmd_copy_buffer(cmd, self.draws.raw, frame.counts.raw, &[copy]);
            }
            stamp(1);
            gpu.barrier(cmd, &[(self.shadow, none, depth_out)]);
            let depth_clear = |v: f32| vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: v, stencil: 0 } };
            let shadow = attach(self.shadow.view, depth_out, vk::AttachmentLoadOp::CLEAR, vk::AttachmentStoreOp::STORE).clear_value(depth_clear(1.0));
            begin(gpu, cmd, side, side, None, Some(shadow));
            area(side, side);
            props(1, &self.pipelines.shadow);
            units(true, &self.pipelines.shadow);
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(self.shadow, depth_out, ready)]);
            stamp(2);

            gpu.barrier(cmd, &[(t.depth_ms, none, depth_out), (t.depth, none, depth_out)]);
            let depth = attach(t.depth_ms.view, depth_out, vk::AttachmentLoadOp::CLEAR, vk::AttachmentStoreOp::STORE)
                .clear_value(depth_clear(0.0))
                .resolve_mode(vk::ResolveModeFlags::SAMPLE_ZERO)
                .resolve_image_view(t.depth.view)
                .resolve_image_layout(depth_out);
            begin(gpu, cmd, t.width, t.height, None, Some(depth));
            area(t.width, t.height);
            props(0, &self.pipelines.depth);
            units(false, &self.pipelines.depth);
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(t.depth, depth_out, ready), (t.ao_raw, none, general), (t.depth_ms, depth_out, depth_out)]);
            stamp(3);

            let (hw, hh) = (half(t.width), half(t.height));
            let contact = self.quality > 0;
            if contact {
                dispatch(self.pipelines.ao, 0, slot::AO_RAW, hw, hh);
            }
            gpu.barrier(cmd, &[(t.ao_raw, general, ready), (t.ao, none, general)]);
            if contact {
                dispatch(self.pipelines.ao_blur, 0, slot::AO, hw, hh);
            }
            gpu.barrier(cmd, &[(t.ao, general, ready), (t.color_ms, none, color_out), (t.color, none, color_out)]);
            stamp(4);

            let smoky = battle.based && battle.smoke.iter().any(|s| *s > 0.01);
            if smoky {
                gpu.barrier(cmd, &[(t.smoke_raw, none, general), (t.smoke, none, general)]);
                dispatch(self.pipelines.smoke, 0, slot::SMOKE_RAW, hw, hh);
                gpu.barrier(cmd, &[(t.smoke_raw, general, ready)]);
                dispatch(self.pipelines.smoke_blur, 0, slot::SMOKE, hw, hh);
                gpu.barrier(cmd, &[(t.smoke, general, ready)]);
            }

            gpu.barrier(cmd, &[(t.room_depth, none, depth_out), (t.room_ms, none, color_out), (t.room_sharp, none, color_out), (t.room_half, none, general), (t.room, none, general)]);
            let color = attach(t.room_ms.view, color_out, vk::AttachmentLoadOp::CLEAR, vk::AttachmentStoreOp::DONT_CARE)
                .resolve_mode(vk::ResolveModeFlags::AVERAGE)
                .resolve_image_view(t.room_sharp.view)
                .resolve_image_layout(color_out);
            let depth = attach(t.room_depth.view, depth_out, vk::AttachmentLoadOp::CLEAR, vk::AttachmentStoreOp::DONT_CARE).clear_value(depth_clear(0.0));
            begin(gpu, cmd, hw, hh, Some(color), Some(depth));
            area(hw, hh);
            bind(self.pipelines.room);
            let near = (1.0 - camera.now.distance / NEARBY).clamp(0.0, 1.0);
            let soft = hh as f32 * (SOFT + (SOFTEST - SOFT) * near * near) * 0.5;
            let (mesh, lod) = (&self.meshes[ROOM], &self.meshes[ROOM].lods[0]);
            send(&Push { vertices: lod.vertices, center: mesh.center, extent: mesh.extent, size: [soft * 14.0 + 4.0; 2], ..base });
            d.cmd_draw_indexed(cmd, lod.index_count, 1, (lod.index_offset / 2) as u32, 0, 0);
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(t.room_sharp, color_out, ready)]);
            let blur = |source: u32, target: u32, center: Vec3, spare: f32| {
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipelines.room_blur);
                send(&Push { source, target, center, size: [spare; 2], ..base });
                d.cmd_dispatch(cmd, hw.div_ceil(8), hh.div_ceil(8), 1);
            };
            blur(slot::ROOM_SHARP, slot::ROOM_HALF, vec3(soft, 0.0, 0.0), soft * 14.0 + 4.0);
            gpu.barrier(cmd, &[(t.room_half, general, ready)]);
            blur(slot::ROOM_HALF, slot::ROOM, vec3(0.0, soft, 0.0), 4.0);
            gpu.barrier(cmd, &[(t.room, general, ready)]);

            let color = attach(t.color_ms.view, color_out, vk::AttachmentLoadOp::DONT_CARE, vk::AttachmentStoreOp::DONT_CARE)
                .resolve_mode(vk::ResolveModeFlags::AVERAGE)
                .resolve_image_view(t.color.view)
                .resolve_image_layout(color_out);
            let depth = attach(t.depth_ms.view, depth_out, vk::AttachmentLoadOp::LOAD, vk::AttachmentStoreOp::DONT_CARE);
            begin(gpu, cmd, t.width, t.height, Some(color), Some(depth));
            area(t.width, t.height);
            props(0, &self.pipelines.scene);
            units(false, &self.pipelines.scene);
            bind(self.pipelines.sky);
            send(&base);
            d.cmd_draw(cmd, 3, 1, 0, 0);
            if smoky {
                bind(self.pipelines.smoke_over);
                d.cmd_draw(cmd, 3, 1, 0, 0);
            }
            bind(self.pipelines.ring);
            d.cmd_draw(cmd, 6, globals.unit_count + 1 + RINGS as u32, 0, 0);
            if !effects.sparks.is_empty() {
                bind(self.pipelines.spark);
                send(&Push { instances: frame.sparks.address, ..base });
                d.cmd_draw(cmd, effects.sparks.len().min(MAX_SPARKS) as u32 * 6, 1, 0, 0);
            }
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(t.color, color_out, ready), (t.half, none, general), (t.bloom, none, general)]);
            stamp(5);

            dispatch(self.pipelines.halve, 0, slot::HALF, hw, hh);
            gpu.barrier(cmd, &[(t.half, general, ready)]);
            let level = |l: u32| ((half(hw).max(16) >> l).max(1), (half(hh).max(16) >> l).max(1));
            for l in 0..slot::BLOOM_LEVELS {
                let (w, h) = level(l);
                let source = if l == 0 { slot::HALF } else { slot::BLOOM + l - 1 };
                dispatch(self.pipelines.bloom_down, source, slot::BLOOM + l, w, h);
                gpu.barrier(cmd, &[(t.bloom, general, general)]);
            }
            for l in (0..slot::BLOOM_LEVELS - 1).rev() {
                let (w, h) = level(l);
                dispatch(self.pipelines.bloom_up, slot::BLOOM + l + 1, slot::BLOOM + l, w, h);
                gpu.barrier(cmd, &[(t.bloom, general, general)]);
            }
            let screen = chain.images[index];
            gpu.barrier(cmd, &[(screen, none, color_out)]);
            stamp(6);

            let output = attach(screen.view, color_out, vk::AttachmentLoadOp::DONT_CARE, vk::AttachmentStoreOp::STORE);
            begin(gpu, cmd, t.width, t.height, Some(output), None);
            bind(self.pipelines.last);
            send(&base);
            d.cmd_draw(cmd, 3, 1, 0, 0);
            if quads > 0 {
                let [wide, high, em, reach] = self.letters;
                bind(self.pipelines.ui);
                send(&Push { instances: frame.quads.address, extent: em, center: vec3(reach, 0.0, 0.0), size: [wide, high], source: self.pictures.1[0], target: self.pictures.1[1], ..base });
                d.cmd_draw(cmd, quads as u32 * 6, 1, 0, 0);
            }
            d.cmd_end_rendering(cmd);

            let mut shot = Arena::default();
            let mut picture = None;
            if capture.is_some() {
                let size = t.width as u64 * t.height as u64 * 4;
                let buffer = gpu.buffer(&mut shot, size, vk::BufferUsageFlags::TRANSFER_DST, true)?;
                let source = Layout::TRANSFER_SRC_OPTIMAL;
                gpu.barrier(cmd, &[(screen, color_out, source)]);
                let region = vk::BufferImageCopy {
                    image_subresource: layers(0, 1),
                    image_extent: vk::Extent3D { width: t.width, height: t.height, depth: 1 },
                    ..Default::default()
                };
                d.cmd_copy_image_to_buffer(cmd, screen.raw, source, buffer.raw, &[region]);
                gpu.barrier(cmd, &[(screen, source, Layout::PRESENT_SRC_KHR)]);
                picture = Some((buffer, size));
            } else {
                gpu.barrier(cmd, &[(screen, color_out, Layout::PRESENT_SRC_KHR)]);
            }
            stamp(7);
            d.end_command_buffer(cmd).map_err(vk_error)?;

            let waits = [vk::SemaphoreSubmitInfo::default().semaphore(frame.acquired).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let signals = [vk::SemaphoreSubmitInfo::default().semaphore(chain.done[index]).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
            let submit = vk::SubmitInfo2::default().wait_semaphore_infos(&waits).signal_semaphore_infos(&signals).command_buffer_infos(&commands);
            d.queue_submit2(gpu.queue, &[submit], frame.fence).map_err(vk_error)?;
            frame.timed = true;
            let (swapchains, indices, semaphores) = ([chain.raw], [index as u32], [chain.done[index]]);
            let present = vk::PresentInfoKHR::default().wait_semaphores(&semaphores).swapchains(&swapchains).image_indices(&indices);
            match gpu.swapchains.queue_present(gpu.queue, &present) {
                Ok(false) => {}
                Ok(true) | Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.stale = true,
                Err(e) => return Err(vk_error(e)),
            }
            self.frame = (self.frame + 1) % FRAMES;
            if let (Some((buffer, size)), Some(path)) = (picture, capture) {
                d.device_wait_idle().map_err(vk_error)?;
                let pixels = std::slice::from_raw_parts(buffer.mapped, size as usize).to_vec();
                self.unsaved = crate::png::save(path, t.width, t.height, &pixels).err().map(|e| e.to_string());
                shot.free(gpu);
            }
            Ok(true)
        }
    }
}

fn layers(level: u32, count: u32) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: level, base_array_layer: 0, layer_count: count }
}

fn attach<'a>(view: vk::ImageView, layout: Layout, load: vk::AttachmentLoadOp, store: vk::AttachmentStoreOp) -> vk::RenderingAttachmentInfo<'a> {
    vk::RenderingAttachmentInfo::default().image_view(view).image_layout(layout).load_op(load).store_op(store)
}

fn begin(gpu: &Gpu, cmd: vk::CommandBuffer, w: u32, h: u32, color: Option<vk::RenderingAttachmentInfo>, depth: Option<vk::RenderingAttachmentInfo>) {
    let extent = vk::Extent2D { width: w, height: h };
    let mut info = vk::RenderingInfo::default().render_area(vk::Rect2D { offset: Default::default(), extent }).layer_count(1);
    if let Some(c) = &color {
        info = info.color_attachments(std::slice::from_ref(c));
    }
    if let Some(z) = &depth {
        info = info.depth_attachment(z);
    }
    unsafe { gpu.device.cmd_begin_rendering(cmd, &info) };
}

fn shrink(gpu: &Gpu, cmd: vk::CommandBuffer, image: &Image, size: u32, levels: u32) {
    let (from, to) = (Layout::TRANSFER_SRC_OPTIMAL, Layout::TRANSFER_DST_OPTIMAL);
    let shift = |level: u32, old: Layout, new: Layout| {
        let barrier = [vk::ImageMemoryBarrier2::default()
            .image(image.raw)
            .old_layout(old)
            .new_layout(new)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: level,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            })];
        unsafe { gpu.device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&barrier)) };
    };
    shift(0, Layout::GENERAL, from);
    for level in 1..levels {
        shift(level, Layout::GENERAL, to);
        let corner = |l: u32| vk::Offset3D { x: (size >> l).max(1) as i32, y: (size >> l).max(1) as i32, z: 1 };
        let region = vk::ImageBlit {
            src_subresource: layers(level - 1, 1),
            src_offsets: [Default::default(), corner(level - 1)],
            dst_subresource: layers(level, 1),
            dst_offsets: [Default::default(), corner(level)],
        };
        unsafe { gpu.device.cmd_blit_image(cmd, image.raw, from, image.raw, to, &[region], vk::Filter::LINEAR) };
        shift(level, to, from);
    }
    gpu.barrier(cmd, &[(*image, from, Layout::SHADER_READ_ONLY_OPTIMAL)]);
}

fn fineness(gpu: &Gpu, quality: u32) -> vk::SampleCountFlags {
    match quality {
        0 => gpu.light,
        1 => vk::SampleCountFlags::TYPE_4,
        _ => gpu.fine,
    }
}

fn screen_format(gpu: &Gpu) -> Result<vk::SurfaceFormatKHR> {
    let formats = unsafe { gpu.surfaces.get_physical_device_surface_formats(gpu.physical, gpu.surface) }.map_err(vk_error)?;
    let wanted = [Format::B8G8R8A8_UNORM, Format::R8G8B8A8_UNORM];
    wanted.iter().find_map(|w| formats.iter().find(|f| f.format == *w)).copied().ok_or("The screen has no usable colour format".into())
}

fn drop_swapchain(gpu: &Gpu, chain: &Swapchain) {
    unsafe {
        for s in &chain.done {
            gpu.device.destroy_semaphore(*s, None);
        }
        gpu.swapchains.destroy_swapchain(chain.raw, None);
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let d = &self.gpu.device;
            let _ = d.device_wait_idle();
            self.sized.free(&self.gpu);
            if let Some(chain) = self.swapchain.take() {
                drop_swapchain(&self.gpu, &chain);
            }
            if let Some(chain) = self.early.take() {
                self.gpu.swapchains.destroy_swapchain(chain.raw, None);
            }
            for f in &self.frames {
                d.destroy_command_pool(f.pool, None);
                d.destroy_fence(f.fence, None);
                d.destroy_semaphore(f.acquired, None);
                d.destroy_query_pool(f.queries, None);
            }
            for p in self.pipelines.all() {
                d.destroy_pipeline(p, None);
            }
            d.destroy_pipeline_layout(self.pipelines.layout, None);
            d.destroy_descriptor_pool(self.set_pool, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            for s in self.samplers {
                d.destroy_sampler(s, None);
            }
            self.pictures.0.free(&self.gpu);
            self.fixed.free(&self.gpu);
        }
    }
}
