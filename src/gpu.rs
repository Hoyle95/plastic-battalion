use crate::log;
use crate::window::Window;
use ash::{khr, vk};
use std::ffi::CStr;

pub type Result<T> = std::result::Result<T, String>;

pub fn vk_error(e: vk::Result) -> String {
    let says = match e {
        vk::Result::ERROR_DEVICE_LOST => "The graphics driver stopped working",
        vk::Result::ERROR_OUT_OF_DEVICE_MEMORY => "The graphics card has run out of memory",
        vk::Result::ERROR_OUT_OF_HOST_MEMORY => "The computer has run out of memory",
        _ => "The graphics driver reported a problem",
    };
    format!("{says} ({e:?})")
}

pub struct Gpu {
    pub weak: bool,
    pub fine: vk::SampleCountFlags,
    pub light: vk::SampleCountFlags,
    _entry: ash::Entry,
    pub instance: ash::Instance,
    pub surfaces: khr::surface::Instance,
    pub surface: vk::SurfaceKHR,
    pub physical: vk::PhysicalDevice,
    pub name: String,
    pub tick: f32,
    memory: vk::PhysicalDeviceMemoryProperties,
    granularity: u64,
    pub device: ash::Device,
    pub swapchains: khr::swapchain::Device,
    pub queue: vk::Queue,
    pub family: u32,
}

struct Block {
    memory: vk::DeviceMemory,
    kind: u32,
    size: u64,
    used: u64,
    mapped: *mut u8,
}

#[derive(Default)]
pub struct Arena {
    blocks: Vec<Block>,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    buffers: Vec<vk::Buffer>,
}

#[derive(Clone, Copy)]
pub struct Image {
    pub raw: vk::Image,
    pub view: vk::ImageView,
    pub aspect: vk::ImageAspectFlags,
}

#[derive(Clone, Copy)]
pub struct Buffer {
    pub raw: vk::Buffer,
    pub address: u64,
    pub mapped: *mut u8,
}

pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub format: vk::Format,
    pub usage: vk::ImageUsageFlags,
    pub samples: vk::SampleCountFlags,
    pub levels: u32,
    pub cube: bool,
}

fn samples(properties: &vk::PhysicalDeviceProperties, wanted: vk::SampleCountFlags) -> vk::SampleCountFlags {
    let able = properties.limits.framebuffer_color_sample_counts & properties.limits.framebuffer_depth_sample_counts;
    if able.contains(wanted) { wanted } else { vk::SampleCountFlags::TYPE_4 }
}

impl Gpu {
    pub fn new(window: &Window, validate: bool) -> Result<Gpu> {
        unsafe {
            let entry = window.loader();
            let app = vk::ApplicationInfo::default().application_name(c"Plastic Battalion").api_version(vk::API_VERSION_1_3);
            let extensions = window.extensions();
            let layers = [c"VK_LAYER_KHRONOS_validation".as_ptr()];
            let info = vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_extension_names(&extensions)
                .enabled_layer_names(if validate { &layers } else { &[] });
            let instance = entry.create_instance(&info, None).map_err(|e| format!("Vulkan could not be started. Try updating your graphics driver.\n\n{}", vk_error(e)))?;
            let surfaces = khr::surface::Instance::new(&entry, &instance);
            let surface = window.surface(instance.handle())?;

            let mut found = Vec::new();
            for physical in instance.enumerate_physical_devices().map_err(vk_error)? {
                let properties = instance.get_physical_device_properties(physical);
                let name = CStr::from_ptr(properties.device_name.as_ptr()).to_string_lossy();
                let api = properties.api_version;
                let (major, minor) = (vk::api_version_major(api), vk::api_version_minor(api));
                if api < vk::API_VERSION_1_3 {
                    log::note(&format!("Graphics card {name}, too old: Vulkan {major}.{minor}"));
                    continue;
                }
                let mut driver = vk::PhysicalDeviceDriverProperties::default();
                instance.get_physical_device_properties2(physical, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut driver));
                let words = |t: &[std::ffi::c_char]| CStr::from_ptr(t.as_ptr()).to_string_lossy().into_owned();
                let memory = instance.get_physical_device_memory_properties(physical);
                let own = memory.memory_heaps[..memory.memory_heap_count as usize].iter().filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).map(|h| h.size).max();
                log::note(&format!("Graphics card {name}, {}, {} MB, Vulkan {major}.{minor}, {} {}", match properties.device_type {
                    vk::PhysicalDeviceType::DISCRETE_GPU => "its own card",
                    vk::PhysicalDeviceType::INTEGRATED_GPU => "part of the processor",
                    vk::PhysicalDeviceType::CPU => "pretend, done by the processor",
                    _ => "another kind",
                }, own.unwrap_or(0) >> 20, words(&driver.driver_name), words(&driver.driver_info)));
                let family = instance.get_physical_device_queue_family_properties(physical).iter().enumerate().position(|(i, q)| {
                    q.queue_flags.contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                        && surfaces.get_physical_device_surface_support(physical, i as u32, surface).unwrap_or(false)
                });
                let Some(family) = family else { continue };
                let score = match properties.device_type {
                    vk::PhysicalDeviceType::DISCRETE_GPU => 3,
                    vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
                    _ => 1,
                };
                found.push((score, physical, family as u32, properties));
            }
            found.sort_by_key(|f| -f.0);
            let priorities = [1.0];
            let names = [khr::swapchain::NAME.as_ptr()];
            let core = vk::PhysicalDeviceFeatures::default()
                .sampler_anisotropy(true)
                .shader_int64(true)
                .shader_image_gather_extended(true)
                .shader_storage_image_read_without_format(true)
                .shader_storage_image_write_without_format(true);
            let open = |physical, family| {
            let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&priorities)];
            let mut v11 = vk::PhysicalDeviceVulkan11Features::default().shader_draw_parameters(true);
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default()
                .buffer_device_address(true)
                .scalar_block_layout(true)
                .descriptor_binding_partially_bound(true)
                .descriptor_indexing(true);
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true).maintenance4(true).shader_demote_to_helper_invocation(true);
            let info = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&names)
                .enabled_features(&core)
                .push_next(&mut v11)
                .push_next(&mut v12)
                .push_next(&mut v13);
            instance.create_device(physical, &info, None)
            };
            let mut trouble = "No graphics card with Vulkan 1.3 was found. Try updating the graphics driver.".to_string();
            let chosen = found.into_iter().find_map(|(_, physical, family, properties)| {
                let name = CStr::from_ptr(properties.device_name.as_ptr()).to_string_lossy();
                match open(physical, family) {
                    Ok(device) => {
                        log::note(&format!("Using {name}"));
                        Some((physical, family, properties, device))
                    }
                    Err(e) => {
                        trouble = format!("{name} is missing something this game needs. Try updating your graphics driver.\n\n{}", vk_error(e));
                        log::note(&trouble);
                        None
                    }
                }
            });
            let (physical, family, properties, device) = chosen.ok_or(trouble)?;
            let weak = properties.device_type != vk::PhysicalDeviceType::DISCRETE_GPU;
            Ok(Gpu {
                name: CStr::from_ptr(properties.device_name.as_ptr()).to_string_lossy().into_owned(),
                weak,
                fine: samples(&properties, if weak { vk::SampleCountFlags::TYPE_4 } else { vk::SampleCountFlags::TYPE_8 }),
                light: samples(&properties, vk::SampleCountFlags::TYPE_2),
                tick: properties.limits.timestamp_period,
                granularity: properties.limits.buffer_image_granularity.max(256),
                memory: instance.get_physical_device_memory_properties(physical),
                swapchains: khr::swapchain::Device::new(&instance, &device),
                queue: device.get_device_queue(family, 0),
                _entry: entry,
                instance,
                surfaces,
                surface,
                physical,
                device,
                family,
            })
        }
    }

    fn memory_kind(&self, bits: u32, wanted: &[vk::MemoryPropertyFlags]) -> Result<u32> {
        for flags in wanted {
            for i in 0..self.memory.memory_type_count {
                if bits >> i & 1 == 1 && self.memory.memory_types[i as usize].property_flags.contains(*flags) {
                    return Ok(i);
                }
            }
        }
        Err("No suitable graphics memory".into())
    }

    pub fn buffer(&self, arena: &mut Arena, size: u64, usage: vk::BufferUsageFlags, host: bool) -> Result<Buffer> {
        use vk::MemoryPropertyFlags as M;
        unsafe {
            let info = vk::BufferCreateInfo::default().size(size.max(16)).usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS);
            let raw = self.device.create_buffer(&info, None).map_err(vk_error)?;
            arena.buffers.push(raw);
            let need = self.device.get_buffer_memory_requirements(raw);
            let visible = M::HOST_VISIBLE | M::HOST_COHERENT;
            let read = usage == vk::BufferUsageFlags::TRANSFER_DST;
            let kinds = if host { [visible | if read { M::HOST_CACHED } else { M::DEVICE_LOCAL }, visible] } else { [M::DEVICE_LOCAL, M::empty()] };
            let kind = self.memory_kind(need.memory_type_bits, &kinds)?;
            let (memory, offset, mapped) = arena.take(self, need, kind, host)?;
            self.device.bind_buffer_memory(raw, memory, offset).map_err(vk_error)?;
            let address = self.device.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(raw));
            Ok(Buffer { raw, address, mapped })
        }
    }

    pub fn image(&self, arena: &mut Arena, i: &ImageInfo) -> Result<Image> {
        use vk::MemoryPropertyFlags as M;
        unsafe {
            let layers = if i.cube { 6 } else { 1 };
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .flags(if i.cube { vk::ImageCreateFlags::CUBE_COMPATIBLE } else { vk::ImageCreateFlags::empty() })
                .format(i.format)
                .extent(vk::Extent3D { width: i.width, height: i.height, depth: 1 })
                .mip_levels(i.levels)
                .array_layers(layers)
                .samples(i.samples)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(i.usage);
            let raw = self.device.create_image(&info, None).map_err(vk_error)?;
            arena.images.push(raw);
            let need = self.device.get_image_memory_requirements(raw);
            let lazy = i.usage.contains(vk::ImageUsageFlags::TRANSIENT_ATTACHMENT);
            let first = if lazy { M::LAZILY_ALLOCATED } else { M::DEVICE_LOCAL };
            let kind = self.memory_kind(need.memory_type_bits, &[first, M::DEVICE_LOCAL, M::empty()])?;
            let (memory, offset, _) = arena.take(self, need, kind, false)?;
            self.device.bind_image_memory(raw, memory, offset).map_err(vk_error)?;
            let depth = matches!(i.format, vk::Format::D32_SFLOAT | vk::Format::D16_UNORM);
            let aspect = if depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
            let mut image = Image { raw, view: vk::ImageView::null(), aspect };
            image.view = self.view(arena, &image, i.format, i.cube, 0, i.levels)?;
            Ok(image)
        }
    }

    pub fn view(&self, arena: &mut Arena, image: &Image, format: vk::Format, cube: bool, level: u32, levels: u32) -> Result<vk::ImageView> {
        let info = vk::ImageViewCreateInfo::default()
            .image(image.raw)
            .view_type(if cube { vk::ImageViewType::CUBE } else { vk::ImageViewType::TYPE_2D })
            .format(format)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: image.aspect,
                base_mip_level: level,
                level_count: levels,
                base_array_layer: 0,
                layer_count: if cube { 6 } else { 1 },
            });
        let view = unsafe { self.device.create_image_view(&info, None) }.map_err(vk_error)?;
        arena.views.push(view);
        Ok(view)
    }

    pub fn barrier(&self, cmd: vk::CommandBuffer, changes: &[(Image, vk::ImageLayout, vk::ImageLayout)]) {
        let mut list = [vk::ImageMemoryBarrier2::default(); 8];
        for (slot, (image, from, to)) in list.iter_mut().zip(changes) {
            let (src_stage, src_access) = usage_of(*from);
            let (dst_stage, dst_access) = usage_of(*to);
            *slot = vk::ImageMemoryBarrier2::default()
                .image(image.raw)
                .old_layout(*from)
                .new_layout(*to)
                .src_stage_mask(src_stage)
                .src_access_mask(src_access)
                .dst_stage_mask(dst_stage)
                .dst_access_mask(dst_access)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: image.aspect,
                    base_mip_level: 0,
                    level_count: vk::REMAINING_MIP_LEVELS,
                    base_array_layer: 0,
                    layer_count: vk::REMAINING_ARRAY_LAYERS,
                });
        }
        let info = vk::DependencyInfo::default().image_memory_barriers(&list[..changes.len()]);
        unsafe { self.device.cmd_pipeline_barrier2(cmd, &info) };
    }

    pub fn shader(&self, code: &[u8]) -> Result<vk::ShaderModule> {
        let words: Vec<u32> = code.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        unsafe { self.device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None) }.map_err(vk_error)
    }
}

fn usage_of(layout: vk::ImageLayout) -> (vk::PipelineStageFlags2, vk::AccessFlags2) {
    use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
    match layout {
        L::UNDEFINED => (S::ALL_COMMANDS, A::empty()),
        L::COLOR_ATTACHMENT_OPTIMAL => (S::COLOR_ATTACHMENT_OUTPUT, A::COLOR_ATTACHMENT_READ | A::COLOR_ATTACHMENT_WRITE),
        L::DEPTH_ATTACHMENT_OPTIMAL => (
            S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS | S::COLOR_ATTACHMENT_OUTPUT,
            A::DEPTH_STENCIL_ATTACHMENT_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_READ,
        ),
        L::SHADER_READ_ONLY_OPTIMAL => (S::FRAGMENT_SHADER | S::COMPUTE_SHADER, A::SHADER_SAMPLED_READ),
        L::GENERAL => (S::COMPUTE_SHADER | S::FRAGMENT_SHADER, A::SHADER_READ | A::SHADER_WRITE),
        L::TRANSFER_SRC_OPTIMAL => (S::ALL_TRANSFER, A::TRANSFER_READ),
        L::TRANSFER_DST_OPTIMAL => (S::ALL_TRANSFER, A::TRANSFER_WRITE),
        L::PRESENT_SRC_KHR => (S::COLOR_ATTACHMENT_OUTPUT, A::empty()),
        _ => (S::ALL_COMMANDS, A::MEMORY_READ | A::MEMORY_WRITE),
    }
}

impl Arena {
    fn take(&mut self, gpu: &Gpu, need: vk::MemoryRequirements, kind: u32, host: bool) -> Result<(vk::DeviceMemory, u64, *mut u8)> {
        let align = need.alignment.max(gpu.granularity);
        for b in &mut self.blocks {
            let at = b.used.next_multiple_of(align);
            if b.kind == kind && b.mapped.is_null() != host && at + need.size <= b.size {
                b.used = at + need.size;
                let mapped = if host { unsafe { b.mapped.add(at as usize) } } else { b.mapped };
                return Ok((b.memory, at, mapped));
            }
        }
        let size = need.size.next_multiple_of(if host { 1 << 20 } else { 8 << 20 });
        unsafe {
            let mut flags = vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            let info = vk::MemoryAllocateInfo::default().allocation_size(size).memory_type_index(kind).push_next(&mut flags);
            let memory = gpu.device.allocate_memory(&info, None).map_err(vk_error)?;
            let mapped = if host {
                gpu.device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).map_err(vk_error)? as *mut u8
            } else {
                std::ptr::null_mut()
            };
            self.blocks.push(Block { memory, kind, size, used: need.size, mapped });
            Ok((memory, 0, mapped))
        }
    }

    pub fn total(&self) -> u64 {
        self.blocks.iter().map(|b| b.size).sum()
    }

    pub fn free(&mut self, gpu: &Gpu) {
        unsafe {
            for v in self.views.drain(..) {
                gpu.device.destroy_image_view(v, None);
            }
            for i in self.images.drain(..) {
                gpu.device.destroy_image(i, None);
            }
            for b in self.buffers.drain(..) {
                gpu.device.destroy_buffer(b, None);
            }
            for b in self.blocks.drain(..) {
                gpu.device.free_memory(b.memory, None);
            }
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_device(None);
            self.surfaces.destroy_surface(self.surface, None);
            self.instance.destroy_instance(None);
        }
    }
}
