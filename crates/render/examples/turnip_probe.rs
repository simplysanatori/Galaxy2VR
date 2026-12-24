//! Headless Vulkan 1.3 probe for Gate 1 on the Steam Frame Turnip shim (and desktop GPUs).
//! Checks FaceShip's required Vulkan features/limits, BC7 support, and compiles its SPIR-V pipelines
//! through the driver's real compiler without needing a WSI swapchain.

use ash::vk;
use std::ffi::CStr;
use std::io::Cursor;

static UBER_SPV: &[u8] = include_bytes!("../shaders/uber.spv");
static COPY_SPV: &[u8] = include_bytes!("../shaders/copy.spv");
static PRESENT_SPV: &[u8] = include_bytes!("../shaders/present.spv");
static EGUI_SPV: &[u8] = include_bytes!("../shaders/egui.spv");
static OVERLAY_SPV: &[u8] = include_bytes!("../shaders/overlay.spv");

const VERTEX_SIZE: u32 = 132; // sb4_gx::vertex::Vertex size
const COLOR_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

fn main() {
    if let Err(e) = run() {
        eprintln!("FAIL: {e}");
        std::process::exit(1);
    }
    println!("TURNIP-PROBE-OK");
}

fn cstr(arr: &[std::ffi::c_char]) -> String {
    unsafe { CStr::from_ptr(arr.as_ptr()) }.to_string_lossy().into_owned()
}

fn run() -> Result<(), String> {
    let entry = unsafe { ash::Entry::load() }.map_err(|e| format!("load Vulkan loader: {e}"))?;
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let info = vk::InstanceCreateInfo::default().application_info(&app);
    let instance = unsafe { entry.create_instance(&info, None) }.map_err(|e| format!("create_instance: {e}"))?;

    let devices = unsafe { instance.enumerate_physical_devices() }.map_err(|e| format!("enumerate_physical_devices: {e}"))?;
    if devices.is_empty() {
        return Err("no Vulkan physical devices found".into());
    }
    let pd = devices[0];

    let mut driver_props = vk::PhysicalDeviceDriverProperties::default();
    let mut push_props = vk::PhysicalDevicePushDescriptorPropertiesKHR::default();
    let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut driver_props).push_next(&mut push_props);
    unsafe { instance.get_physical_device_properties2(pd, &mut props2) };
    let props = props2.properties;

    let mut f12 = vk::PhysicalDeviceVulkan12Features::default();
    let mut f13 = vk::PhysicalDeviceVulkan13Features::default();
    let mut feats2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut f12).push_next(&mut f13);
    unsafe { instance.get_physical_device_features2(pd, &mut feats2) };
    let f10 = feats2.features;

    let exts = unsafe { instance.enumerate_device_extension_properties(pd) }.map_err(|e| format!("enumerate_device_extension_properties: {e}"))?;
    let has = |name: &CStr| exts.iter().any(|e| unsafe { CStr::from_ptr(e.extension_name.as_ptr()) } == name);

    let families = unsafe { instance.get_physical_device_queue_family_properties(pd) };
    let gfx_family = families
        .iter()
        .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
        .ok_or("no graphics queue family")?;
    let timestamp_bits = families[gfx_family].timestamp_valid_bits;

    let bc7_unorm = unsafe { instance.get_physical_device_format_properties(pd, vk::Format::BC7_UNORM_BLOCK) };
    let bc7_srgb = unsafe { instance.get_physical_device_format_properties(pd, vk::Format::BC7_SRGB_BLOCK) };

    println!("device: {}", cstr(&props.device_name));
    println!("driver: {} ({})", cstr(&driver_props.driver_name), cstr(&driver_props.driver_info));
    println!(
        "api_version: {}.{}.{}",
        vk::api_version_major(props.api_version),
        vk::api_version_minor(props.api_version),
        vk::api_version_patch(props.api_version)
    );
    println!("max_image_dimension_2d: {}", props.limits.max_image_dimension2_d);
    println!("max_push_descriptors: {}", push_props.max_push_descriptors);
    println!("framebuffer_color_samples: {:?}", props.limits.framebuffer_color_sample_counts);
    println!("framebuffer_depth_samples: {:?}", props.limits.framebuffer_depth_sample_counts);
    println!("timestamp_valid_bits: {}, timestamp_period_ns: {}", timestamp_bits, props.limits.timestamp_period);
    println!("feature dual_src_blend: {}", f10.dual_src_blend == vk::TRUE);
    println!("feature sampler_anisotropy: {}", f10.sampler_anisotropy == vk::TRUE);
    println!("feature texture_compression_bc: {}", f10.texture_compression_bc == vk::TRUE);
    println!("feature logic_op: {}", f10.logic_op == vk::TRUE);
    println!("feature independent_blend: {}", f10.independent_blend == vk::TRUE);
    println!("feature fragment_stores_and_atomics: {}", f10.fragment_stores_and_atomics == vk::TRUE);
    println!("feature dynamic_rendering: {}", f13.dynamic_rendering == vk::TRUE);
    println!("feature synchronization2: {}", f13.synchronization2 == vk::TRUE);
    println!("feature timeline_semaphore: {}", f12.timeline_semaphore == vk::TRUE);
    println!("ext VK_KHR_swapchain: {}", has(ash::khr::swapchain::NAME));
    println!("ext VK_KHR_push_descriptor: {}", has(ash::khr::push_descriptor::NAME));
    println!("ext VK_EXT_memory_budget: {}", has(ash::ext::memory_budget::NAME));
    println!("ext VK_KHR_present_id: {}", has(ash::khr::present_id::NAME));
    println!("ext VK_KHR_present_wait: {}", has(ash::khr::present_wait::NAME));
    println!(
        "format BC7_UNORM sampled: {}, BC7_SRGB sampled: {}",
        bc7_unorm.optimal_tiling_features.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE),
        bc7_srgb.optimal_tiling_features.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE)
    );

    // Check FaceShip's hard requirements.
    if props.api_version < vk::API_VERSION_1_3 {
        return Err("Vulkan API < 1.3".into());
    }
    if f10.dual_src_blend != vk::TRUE || f10.sampler_anisotropy != vk::TRUE {
        return Err("missing dual_src_blend or sampler_anisotropy".into());
    }
    if f13.dynamic_rendering != vk::TRUE || f13.synchronization2 != vk::TRUE {
        return Err("missing dynamic_rendering or synchronization2".into());
    }
    if !has(ash::khr::push_descriptor::NAME) {
        return Err("missing VK_KHR_push_descriptor".into());
    }
    if push_props.max_push_descriptors < 21 {
        return Err(format!("maxPushDescriptors {} < 21", push_props.max_push_descriptors));
    }

    // Create logical device with FaceShip's exact requested features (without WSI swapchain).
    let priorities = [1.0f32];
    let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(gfx_family as u32).queue_priorities(&priorities)];
    let enabled_features = vk::PhysicalDeviceFeatures::default()
        .texture_compression_bc(f10.texture_compression_bc == vk::TRUE)
        .independent_blend(f10.independent_blend == vk::TRUE)
        .logic_op(f10.logic_op == vk::TRUE)
        .dual_src_blend(true)
        .sampler_anisotropy(true)
        .fragment_stores_and_atomics(f10.fragment_stores_and_atomics == vk::TRUE);
    let mut enabled_13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true);
    let dev_exts = [ash::khr::push_descriptor::NAME.as_ptr()];
    let dev_info = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .enabled_extension_names(&dev_exts)
        .enabled_features(&enabled_features)
        .push_next(&mut enabled_13);
    let device = unsafe { instance.create_device(pd, &dev_info, None) }.map_err(|e| format!("create_device: {e}"))?;
    println!("device_created: true");

    let make_shader = |name: &str, bytes: &[u8]| -> Result<vk::ShaderModule, String> {
        let code = ash::util::read_spv(&mut Cursor::new(bytes)).map_err(|e| format!("read {name}: {e}"))?;
        unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None) }
            .map_err(|e| format!("create_shader_module {name}: {e}"))
    };

    // 1. uber.spv: exact 21-binding push-descriptor layout + push constants.
    let mut uber_bindings = vec![vk::DescriptorSetLayoutBinding::default()
        .binding(0)
        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
        .descriptor_count(1)
        .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)];
    for i in 0..8 {
        uber_bindings.push(
            vk::DescriptorSetLayoutBinding::default()
                .binding(1 + i)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        );
        uber_bindings.push(
            vk::DescriptorSetLayoutBinding::default()
                .binding(9 + i)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        );
    }
    uber_bindings.push(
        vk::DescriptorSetLayoutBinding::default()
            .binding(17)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT),
    );
    for n in [18, 19, 20] {
        uber_bindings.push(
            vk::DescriptorSetLayoutBinding::default()
                .binding(n)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        );
    }
    let uber_set = unsafe {
        device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default()
                .flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR)
                .bindings(&uber_bindings),
            None,
        )
    }
    .map_err(|e| format!("uber set layout: {e}"))?;
    let uber_pc = [vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
        .size(std::mem::size_of::<sb4_gx::frame::Blocks>() as u32)];
    let uber_layout = unsafe {
        device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&[uber_set]).push_constant_ranges(&uber_pc),
            None,
        )
    }
    .map_err(|e| format!("uber pipeline layout: {e}"))?;
    let uber_mod = make_shader("uber.spv", UBER_SPV)?;

    let uber_variants: &[(&str, &CStr, &CStr, bool, vk::SampleCountFlags, bool, bool)] = &[
        // (label, vs, fs, is_line, samples, blend, logic_op)
        ("uber_main_1x_opaque", c"vs_main", c"fs_main", false, vk::SampleCountFlags::TYPE_1, false, false),
        ("uber_main_1x_blend", c"vs_main", c"fs_main", false, vk::SampleCountFlags::TYPE_1, true, false),
        ("uber_main_1x_logic", c"vs_main", c"fs_main", false, vk::SampleCountFlags::TYPE_1, false, true),
        ("uber_cutout_1x", c"vs_main", c"fs_cutout", false, vk::SampleCountFlags::TYPE_1, false, false),
        ("uber_ztex_1x", c"vs_main", c"fs_ztex", false, vk::SampleCountFlags::TYPE_1, false, false),
        ("uber_line_1x", c"vs_line", c"fs_main", true, vk::SampleCountFlags::TYPE_1, true, false),
        ("uber_point_1x", c"vs_point", c"fs_main", false, vk::SampleCountFlags::TYPE_1, true, false),
        ("uber_main_4x_opaque", c"vs_main", c"fs_main", false, vk::SampleCountFlags::TYPE_4, false, false),
        ("uber_main_4x_blend", c"vs_main", c"fs_main", false, vk::SampleCountFlags::TYPE_4, true, false),
        ("uber_cutout_4x", c"vs_main", c"fs_cutout", false, vk::SampleCountFlags::TYPE_4, false, false),
        ("uber_ztex_4x", c"vs_main", c"fs_ztex", false, vk::SampleCountFlags::TYPE_4, false, false),
    ];

    let binding = |n: u32| {
        vk::VertexInputBindingDescription::default()
            .binding(n)
            .stride(VERTEX_SIZE)
            .input_rate(vk::VertexInputRate::VERTEX)
    };
    let all_bindings = [binding(0), binding(1)];
    let attr = |location: u32, format: vk::Format, offset: u32| {
        vk::VertexInputAttributeDescription::default().location(location).binding(0).format(format).offset(offset)
    };
    let f3 = vk::Format::R32G32B32_SFLOAT;
    let f4 = vk::Format::R32G32B32A32_SFLOAT;
    let all_attrs = [
        attr(0, f3, 0),
        attr(1, f3, 12),
        attr(2, f3, 24),
        attr(3, f3, 36),
        attr(4, vk::Format::R8G8B8A8_UNORM, 48),
        attr(5, vk::Format::R8G8B8A8_UNORM, 52),
        attr(6, f4, 56),
        attr(7, f4, 72),
        attr(8, f4, 88),
        attr(9, f4, 104),
        attr(10, vk::Format::R8G8B8A8_UINT, 120),
        attr(11, vk::Format::R8G8B8A8_UINT, 124),
        attr(12, vk::Format::R8G8B8A8_UINT, 128),
        attr(13, f3, 0).binding(1),
        attr(14, vk::Format::R8G8B8A8_UINT, 120).binding(1),
    ];

    let mut compiled = 0u32;
    for &(label, vs, fs, is_line, samples, blend_on, logic_on) in uber_variants {
        if logic_on && f10.logic_op != vk::TRUE {
            println!("pipeline {label}: skipped (no logic_op)");
            continue;
        }
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(uber_mod).name(vs),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(uber_mod).name(fs),
        ];
        let v_bindings = &all_bindings[..if is_line { 2 } else { 1 }];
        let v_attrs = &all_attrs[..if is_line { 15 } else { 13 }];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(v_bindings)
            .vertex_attribute_descriptions(v_attrs);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(samples);
        let depth = vk::PipelineDepthStencilStateCreateInfo::default();
        let mut att = vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA);
        if blend_on {
            att = att
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
                .alpha_blend_op(vk::BlendOp::ADD);
        }
        let atts = [att];
        let mut blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&atts);
        if logic_on {
            blend = blend.logic_op_enable(true).logic_op(vk::LogicOp::XOR);
        }
        let dyn_states = [
            vk::DynamicState::VIEWPORT,
            vk::DynamicState::SCISSOR,
            vk::DynamicState::CULL_MODE,
            vk::DynamicState::FRONT_FACE,
            vk::DynamicState::DEPTH_TEST_ENABLE,
            vk::DynamicState::DEPTH_WRITE_ENABLE,
            vk::DynamicState::DEPTH_COMPARE_OP,
        ];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let color_formats = [COLOR_FORMAT];
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&color_formats)
            .depth_attachment_format(DEPTH_FORMAT);
        let gp = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(uber_layout)
            .push_next(&mut rendering);
        let pipe = unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[gp], None) }
            .map_err(|(_, e)| format!("compile {label}: {e}"))?[0];
        unsafe { device.destroy_pipeline(pipe, None) };
        compiled += 1;
        println!("pipeline {label}: ok");
    }

    // 2. copy.spv
    let copy_bindings = [
        vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default().binding(2).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
    ];
    let copy_set = unsafe {
        device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR).bindings(&copy_bindings),
            None,
        )
    }
    .map_err(|e| format!("copy set layout: {e}"))?;
    let copy_pc = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT).size(64)];
    let copy_layout = unsafe {
        device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[copy_set]).push_constant_ranges(&copy_pc), None)
    }
    .map_err(|e| format!("copy layout: {e}"))?;
    let copy_mod = make_shader("copy.spv", COPY_SPV)?;
    for (label, fs) in [
        ("copy_color", c"fs_copy_color"),
        ("copy_depth", c"fs_copy_depth"),
        ("copy_show", c"fs_show"),
        ("copy_read", c"fs_read"),
    ] {
        compile_simple(&device, copy_layout, copy_mod, c"vs_copy", fs, COLOR_FORMAT)?;
        compiled += 1;
        println!("pipeline {label}: ok");
    }

    // 3. present.spv
    let present_bindings = [
        vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default().binding(2).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default().binding(3).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
    ];
    let present_set = unsafe {
        device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR).bindings(&present_bindings),
            None,
        )
    }
    .map_err(|e| format!("present set layout: {e}"))?;
    let present_pc = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::FRAGMENT).size(128)];
    let present_layout = unsafe {
        device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[present_set]).push_constant_ranges(&present_pc), None)
    }
    .map_err(|e| format!("present layout: {e}"))?;
    let present_mod = make_shader("present.spv", PRESENT_SPV)?;
    compile_simple(&device, present_layout, present_mod, c"vs_present", c"fs_present", vk::Format::B8G8R8A8_SRGB)?;
    compiled += 1;
    println!("pipeline present: ok");

    // 4. egui.spv
    let ui_bindings = [
        vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT),
    ];
    let ui_set = unsafe {
        device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR).bindings(&ui_bindings),
            None,
        )
    }
    .map_err(|e| format!("ui set layout: {e}"))?;
    let egui_pc = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(24)];
    let egui_layout = unsafe {
        device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[ui_set]).push_constant_ranges(&egui_pc), None)
    }
    .map_err(|e| format!("egui layout: {e}"))?;
    let egui_mod = make_shader("egui.spv", EGUI_SPV)?;
    {
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(egui_mod).name(c"vs_egui"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(egui_mod).name(c"fs_egui"),
        ];
        let v_bindings = [vk::VertexInputBindingDescription::default().binding(0).stride(20).input_rate(vk::VertexInputRate::VERTEX)];
        let v_attrs = [
            vk::VertexInputAttributeDescription::default().location(0).binding(0).format(vk::Format::R32G32_SFLOAT).offset(0),
            vk::VertexInputAttributeDescription::default().location(1).binding(0).format(vk::Format::R32G32_SFLOAT).offset(8),
            vk::VertexInputAttributeDescription::default().location(2).binding(0).format(vk::Format::R8G8B8A8_UNORM).offset(16),
        ];
        let vi = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&v_bindings).vertex_attribute_descriptions(&v_attrs);
        let asm = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let rast = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).line_width(1.0);
        let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let atts = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
        let bl = vk::PipelineColorBlendStateCreateInfo::default().attachments(&atts);
        let ds = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&ds);
        let fmts = [vk::Format::B8G8R8A8_SRGB];
        let mut rend = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts);
        let gp = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages).vertex_input_state(&vi).input_assembly_state(&asm).viewport_state(&vp)
            .rasterization_state(&rast).multisample_state(&ms).color_blend_state(&bl).dynamic_state(&dy)
            .layout(egui_layout).push_next(&mut rend);
        let pipe = unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[gp], None) }
            .map_err(|(_, e)| format!("compile egui: {e}"))?[0];
        unsafe { device.destroy_pipeline(pipe, None) };
        compiled += 1;
        println!("pipeline egui: ok");
    }

    // 5. overlay.spv
    let ov_pc = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(8)];
    let ov_layout = unsafe {
        device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[ui_set]).push_constant_ranges(&ov_pc), None)
    }
    .map_err(|e| format!("overlay layout: {e}"))?;
    let ov_mod = make_shader("overlay.spv", OVERLAY_SPV)?;
    {
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(ov_mod).name(c"vs_overlay"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(ov_mod).name(c"fs_overlay"),
        ];
        let v_bindings = [vk::VertexInputBindingDescription::default().binding(0).stride(40).input_rate(vk::VertexInputRate::INSTANCE)];
        let v_attrs = [
            vk::VertexInputAttributeDescription::default().location(0).binding(0).format(vk::Format::R32G32B32A32_SFLOAT).offset(0),
            vk::VertexInputAttributeDescription::default().location(1).binding(0).format(vk::Format::R32G32B32A32_SFLOAT).offset(16),
            vk::VertexInputAttributeDescription::default().location(2).binding(0).format(vk::Format::R8G8B8A8_UNORM).offset(32),
            vk::VertexInputAttributeDescription::default().location(3).binding(0).format(vk::Format::R8G8B8A8_UNORM).offset(36),
        ];
        let vi = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&v_bindings).vertex_attribute_descriptions(&v_attrs);
        let asm = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let rast = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).line_width(1.0);
        let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let atts = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
        let bl = vk::PipelineColorBlendStateCreateInfo::default().attachments(&atts);
        let ds = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&ds);
        let fmts = [vk::Format::B8G8R8A8_SRGB];
        let mut rend = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts);
        let gp = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages).vertex_input_state(&vi).input_assembly_state(&asm).viewport_state(&vp)
            .rasterization_state(&rast).multisample_state(&ms).color_blend_state(&bl).dynamic_state(&dy)
            .layout(ov_layout).push_next(&mut rend);
        let pipe = unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[gp], None) }
            .map_err(|(_, e)| format!("compile overlay: {e}"))?[0];
        unsafe { device.destroy_pipeline(pipe, None) };
        compiled += 1;
        println!("pipeline overlay: ok");
    }

    println!("pipelines_compiled: {compiled}");

    unsafe {
        device.destroy_shader_module(ov_mod, None);
        device.destroy_pipeline_layout(ov_layout, None);
        device.destroy_shader_module(egui_mod, None);
        device.destroy_pipeline_layout(egui_layout, None);
        device.destroy_descriptor_set_layout(ui_set, None);
        device.destroy_shader_module(present_mod, None);
        device.destroy_pipeline_layout(present_layout, None);
        device.destroy_descriptor_set_layout(present_set, None);
        device.destroy_shader_module(copy_mod, None);
        device.destroy_pipeline_layout(copy_layout, None);
        device.destroy_descriptor_set_layout(copy_set, None);
        device.destroy_shader_module(uber_mod, None);
        device.destroy_pipeline_layout(uber_layout, None);
        device.destroy_descriptor_set_layout(uber_set, None);
        device.destroy_device(None);
        instance.destroy_instance(None);
    }
    Ok(())
}

fn compile_simple(
    device: &ash::Device,
    layout: vk::PipelineLayout,
    module: vk::ShaderModule,
    vs: &CStr,
    fs: &CStr,
    format: vk::Format,
) -> Result<(), String> {
    let stages = [
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(module).name(vs),
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(module).name(fs),
    ];
    let vi = vk::PipelineVertexInputStateCreateInfo::default();
    let asm = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let rast = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).line_width(1.0);
    let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let atts = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
    let bl = vk::PipelineColorBlendStateCreateInfo::default().attachments(&atts);
    let ds = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&ds);
    let fmts = [format];
    let mut rend = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts);
    let gp = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages).vertex_input_state(&vi).input_assembly_state(&asm).viewport_state(&vp)
        .rasterization_state(&rast).multisample_state(&ms).color_blend_state(&bl).dynamic_state(&dy)
        .layout(layout).push_next(&mut rend);
    let pipe = unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[gp], None) }
        .map_err(|(_, e)| format!("compile pipeline: {e}"))?[0];
    unsafe { device.destroy_pipeline(pipe, None) };
    Ok(())
}
