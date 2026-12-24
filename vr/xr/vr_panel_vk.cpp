// The settings panel's picture on Vulkan (vr_panel.h): FaceShip's painter
// (crates/render/src/painter.rs, shaders/egui.wgsl) in this renderer's terms.
// The picture is an R8G8B8A8_UNORM image with sRGB bytes, premultiplied, its
// rows stored bottom up as vrdraw::Draw::quad takes them.
#include "../gx/vk_device.h"  // first: Vulkan without prototypes
#include "../gx/vk_mem.h"
#include "../gx/vk_spirv.h"

#include <math.h>
#include <string.h>

#include <algorithm>
#include <unordered_map>

#include "port/port.h"
#include "vr_panel.h"

namespace vrpanel {
namespace {

using namespace gpu::vk;

const char* kVs = R"(#version 450
layout(push_constant) uniform PC { vec2 size; };
layout(location = 0) in vec2 pos;
layout(location = 1) in vec2 uv;
layout(location = 2) in vec4 color;
layout(location = 0) out vec2 vUv;
layout(location = 1) out vec4 vColor;
void main() {
    vUv = uv;
    vColor = color;
    vec2 at = pos / size * 2.0 - 1.0;
    gl_Position = vec4(at.x, -at.y, 0.0, 1.0);  // rows bottom up
}
)";

const char* kFs = R"(#version 450
layout(set = 0, binding = 0) uniform sampler2D uTex;
layout(location = 0) in vec2 vUv;
layout(location = 1) in vec4 vColor;
layout(location = 0) out vec4 oColor;
vec3 toGamma(vec3 c) { return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)); }
void main() {
    vec4 t = texture(uTex, vUv);
    vec4 c = vColor * vec4(toGamma(t.rgb), t.a);
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    oColor = vec4(c.rgb + (noise - 0.5) * 0.95 / 255.0, c.a);
}
)";

struct Image {
    VkImage image = VK_NULL_HANDLE;
    VkImageView view = VK_NULL_HANDLE;
    Allocation mem;
    uint32_t handle = 0;
    int width = 0, height = 0;
    int sampler = 0;
};

VkSampler sSamplers[6];  // wrap * 2 + nearest
VkDescriptorSetLayout sSetLayout = VK_NULL_HANDLE;
VkPipelineLayout sLayout = VK_NULL_HANDLE;
VkPipeline sPipeline = VK_NULL_HANDLE;
bool sFailed = false;
Image sPicture;
std::unordered_map<uint32_t, Image> sTextures;

bool makeImage(Image* out, int w, int h, VkFormat format, VkImageUsageFlags usage, const char* name) {
    VkDevice dev = device().device;
    VkImageCreateInfo ci{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO};
    ci.imageType = VK_IMAGE_TYPE_2D;
    ci.format = format;
    ci.extent = {(uint32_t)w, (uint32_t)h, 1};
    ci.mipLevels = ci.arrayLayers = 1;
    ci.samples = VK_SAMPLE_COUNT_1_BIT;
    ci.tiling = VK_IMAGE_TILING_OPTIMAL;
    ci.usage = VK_IMAGE_USAGE_SAMPLED_BIT | usage;
    Image im;
    if (vkCreateImage(dev, &ci, nullptr, &im.image) != VK_SUCCESS) return false;
    VkMemoryRequirements req;
    vkGetImageMemoryRequirements(dev, im.image, &req);
    if (!allocateMemory(req, MemUse::Device, MemCat::Texture, false, &im.mem, name)) {
        vkDestroyImage(dev, im.image, nullptr);
        return false;
    }
    VkImageViewCreateInfo vi{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO};
    vi.image = im.image;
    vi.viewType = VK_IMAGE_VIEW_TYPE_2D;
    vi.format = format;
    vi.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
    if (vkBindImageMemory(dev, im.image, im.mem.memory, 0) != VK_SUCCESS || vkCreateImageView(dev, &vi, nullptr, &im.view) != VK_SUCCESS) {
        vkDestroyImage(dev, im.image, nullptr);
        freeMemory(im.mem);
        return false;
    }
    setName(VK_OBJECT_TYPE_IMAGE, (uint64_t)im.image, name);
    im.handle = registerImage(im.image, im.view, im.view, format, (uint32_t)w, (uint32_t)h, VK_IMAGE_LAYOUT_UNDEFINED);
    im.width = w;
    im.height = h;
    *out = im;
    return true;
}

void drop(const Image& im) {
    deferUntilDone([im] {
        Allocation mem = im.mem;
        unregisterImage(im.handle);
        vkDestroyImageView(device().device, im.view, nullptr);
        vkDestroyImage(device().device, im.image, nullptr);
        freeMemory(mem);
    });
}

VkShaderModule module(gpu::SpirvStage stage, const char* glsl) {
    std::vector<uint32_t> words;
    std::string log;
    if (!gpu::spirvCompileGlsl(stage, glsl, &words, &log)) {
        port_log("vr panel: shader: %s", log.c_str());
        return VK_NULL_HANDLE;
    }
    VkShaderModuleCreateInfo ci{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
    ci.codeSize = words.size() * 4;
    ci.pCode = words.data();
    VkShaderModule m = VK_NULL_HANDLE;
    vkCreateShaderModule(device().device, &ci, nullptr, &m);
    return m;
}

bool makePipeline() {
    VkDevice dev = device().device;
    for (int i = 0; i < 6; i++) {
        VkSamplerCreateInfo si{VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO};
        si.magFilter = si.minFilter = i & 1 ? VK_FILTER_NEAREST : VK_FILTER_LINEAR;
        si.addressModeU = si.addressModeV = si.addressModeW = i / 2 == 0   ? VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE
                                                              : i / 2 == 1 ? VK_SAMPLER_ADDRESS_MODE_REPEAT
                                                                           : VK_SAMPLER_ADDRESS_MODE_MIRRORED_REPEAT;
        if (vkCreateSampler(dev, &si, nullptr, &sSamplers[i]) != VK_SUCCESS) return false;
    }
    VkDescriptorSetLayoutBinding b{0, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, nullptr};
    VkDescriptorSetLayoutCreateInfo dl{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO};
    dl.flags = VK_DESCRIPTOR_SET_LAYOUT_CREATE_PUSH_DESCRIPTOR_BIT_KHR;
    dl.bindingCount = 1;
    dl.pBindings = &b;
    if (vkCreateDescriptorSetLayout(dev, &dl, nullptr, &sSetLayout) != VK_SUCCESS) return false;
    VkPushConstantRange pr{VK_SHADER_STAGE_VERTEX_BIT, 0, 8};
    VkPipelineLayoutCreateInfo pl{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
    pl.setLayoutCount = 1;
    pl.pSetLayouts = &sSetLayout;
    pl.pushConstantRangeCount = 1;
    pl.pPushConstantRanges = &pr;
    if (vkCreatePipelineLayout(dev, &pl, nullptr, &sLayout) != VK_SUCCESS) return false;

    VkPipelineShaderStageCreateInfo st[2] = {{VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO}, {VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO}};
    st[0].stage = VK_SHADER_STAGE_VERTEX_BIT;
    st[0].module = module(gpu::SpirvStage::Vertex, kVs);
    st[1].stage = VK_SHADER_STAGE_FRAGMENT_BIT;
    st[1].module = module(gpu::SpirvStage::Fragment, kFs);
    st[0].pName = st[1].pName = "main";
    if (!st[0].module || !st[1].module) return false;
    VkVertexInputBindingDescription vb{0, sizeof(GalaxyVrPanelVertex), VK_VERTEX_INPUT_RATE_VERTEX};
    VkVertexInputAttributeDescription va[3] = {{0, 0, VK_FORMAT_R32G32_SFLOAT, offsetof(GalaxyVrPanelVertex, x)},
                                               {1, 0, VK_FORMAT_R32G32_SFLOAT, offsetof(GalaxyVrPanelVertex, u)},
                                               {2, 0, VK_FORMAT_R8G8B8A8_UNORM, offsetof(GalaxyVrPanelVertex, rgba)}};
    VkPipelineVertexInputStateCreateInfo vi{VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO};
    vi.vertexBindingDescriptionCount = 1;
    vi.pVertexBindingDescriptions = &vb;
    vi.vertexAttributeDescriptionCount = 3;
    vi.pVertexAttributeDescriptions = va;
    VkPipelineInputAssemblyStateCreateInfo ia{VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO};
    ia.topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST;
    VkPipelineViewportStateCreateInfo vp{VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO};
    vp.viewportCount = vp.scissorCount = 1;
    VkPipelineRasterizationStateCreateInfo rs{VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO};
    rs.polygonMode = VK_POLYGON_MODE_FILL;
    rs.cullMode = VK_CULL_MODE_NONE;
    rs.lineWidth = 1.0f;
    VkPipelineMultisampleStateCreateInfo ms{VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO};
    ms.rasterizationSamples = VK_SAMPLE_COUNT_1_BIT;
    VkPipelineColorBlendAttachmentState ba{};
    ba.colorWriteMask = 0xF;
    ba.blendEnable = VK_TRUE;
    ba.srcColorBlendFactor = VK_BLEND_FACTOR_ONE;
    ba.dstColorBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA;
    ba.srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_DST_ALPHA;
    ba.dstAlphaBlendFactor = VK_BLEND_FACTOR_ONE;
    VkPipelineColorBlendStateCreateInfo cb{VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO};
    cb.attachmentCount = 1;
    cb.pAttachments = &ba;
    const VkDynamicState dyn[] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR};
    VkPipelineDynamicStateCreateInfo ds{VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO};
    ds.dynamicStateCount = 2;
    ds.pDynamicStates = dyn;
    const VkFormat format = VK_FORMAT_R8G8B8A8_UNORM;
    VkPipelineRenderingCreateInfoKHR ri{VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO_KHR};
    ri.colorAttachmentCount = 1;
    ri.pColorAttachmentFormats = &format;
    VkGraphicsPipelineCreateInfo pi{VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO};
    pi.pNext = &ri;
    pi.stageCount = 2;
    pi.pStages = st;
    pi.pVertexInputState = &vi;
    pi.pInputAssemblyState = &ia;
    pi.pViewportState = &vp;
    pi.pRasterizationState = &rs;
    pi.pMultisampleState = &ms;
    pi.pColorBlendState = &cb;
    pi.pDynamicState = &ds;
    pi.layout = sLayout;
    return vkCreateGraphicsPipelines(dev, VK_NULL_HANDLE, 1, &pi, nullptr, &sPipeline) == VK_SUCCESS;
}

bool ready() {
    if (sPipeline) return true;
    if (sFailed || !deviceReady()) return false;
    sFailed = !makePipeline() || !makeImage(&sPicture, GALAXY_VR_PANEL_WIDTH, GALAXY_VR_PANEL_HEIGHT, VK_FORMAT_R8G8B8A8_UNORM,
                                            VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT, "vr panel");
    if (sFailed) port_log("vr panel: no pipeline: the settings panel stays away");
    return !sFailed;
}

void toSampling(uint32_t handle) {
    transitionImage(handle, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, VK_ACCESS_2_SHADER_SAMPLED_READ_BIT);
}

void apply(const Texture& t) {
    auto it = sTextures.find(t.id);
    if (t.width <= 0) {
        if (it == sTextures.end()) return;
        drop(it->second);
        sTextures.erase(it);
        return;
    }
    if (t.whole && it != sTextures.end() && (it->second.width != t.width || it->second.height != t.height)) {
        drop(it->second);
        sTextures.erase(it);
        it = sTextures.end();
    }
    if (it == sTextures.end()) {
        Image im;
        if (!t.whole || !makeImage(&im, t.width, t.height, VK_FORMAT_R8G8B8A8_SRGB, VK_IMAGE_USAGE_TRANSFER_DST_BIT, "vr panel texture")) return;
        it = sTextures.emplace(t.id, im).first;
    }
    Image& im = it->second;
    im.sampler = (t.wrap >= 0 && t.wrap < 3 ? t.wrap : 0) * 2 + (t.nearest ? 1 : 0);
    if (t.x < 0 || t.y < 0 || t.x + t.width > im.width || t.y + t.height > im.height) return;
    ScratchAlloc s = scratch(t.rgba.size(), 16);
    if (!s.ptr) return;
    memcpy(s.ptr, t.rgba.data(), t.rgba.size());
    transitionImage(im.handle, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_PIPELINE_STAGE_2_ALL_TRANSFER_BIT, VK_ACCESS_2_TRANSFER_WRITE_BIT);
    VkBufferImageCopy region{};
    region.bufferOffset = s.offset;
    region.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
    region.imageOffset = {t.x, t.y, 0};
    region.imageExtent = {(uint32_t)t.width, (uint32_t)t.height, 1};
    vkCmdCopyBufferToImage(commandBuffer(), s.buffer, im.image, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &region);
}

}  // namespace

uint32_t draw(const std::vector<Texture>& textures, const Mesh& mesh) {
    if (!ready()) return 0;
    for (const Texture& t : textures) apply(t);
    for (const GalaxyVrPanelBatch& b : mesh.batches) {
        auto it = sTextures.find(b.texture);
        if (it != sTextures.end()) toSampling(it->second.handle);
    }
    const VkDeviceSize vertexBytes = mesh.vertices.size() * sizeof(GalaxyVrPanelVertex), indexBytes = mesh.indices.size() * 4;
    ScratchAlloc v{}, i{};
    if (vertexBytes && indexBytes) {
        v = scratch(vertexBytes, 16);
        i = scratch(indexBytes, 16);
        if (!v.ptr || !i.ptr) return sPicture.handle;
        memcpy(v.ptr, mesh.vertices.data(), vertexBytes);
        memcpy(i.ptr, mesh.indices.data(), indexBytes);
    }
    const uint32_t w = GALAXY_VR_PANEL_WIDTH, h = GALAXY_VR_PANEL_HEIGHT;
    transitionImage(sPicture.handle, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                    VK_ACCESS_2_COLOR_ATTACHMENT_READ_BIT | VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    VkRenderingAttachmentInfoKHR att{VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO_KHR};
    att.imageView = sPicture.view;
    att.imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL;
    att.loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR;
    att.storeOp = VK_ATTACHMENT_STORE_OP_STORE;
    VkRenderingInfoKHR ri{VK_STRUCTURE_TYPE_RENDERING_INFO_KHR};
    ri.renderArea = {{0, 0}, {w, h}};
    ri.layerCount = 1;
    ri.colorAttachmentCount = 1;
    ri.pColorAttachments = &att;
    VkCommandBuffer cmd = commandBuffer();
    vkCmdBeginRenderingKHR(cmd, &ri);
    if (i.ptr) {
        VkViewport vp{0.0f, 0.0f, (float)w, (float)h, 0.0f, 1.0f};
        const float size[2] = {(float)w, (float)h};
        vkCmdSetViewport(cmd, 0, 1, &vp);
        vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, sPipeline);
        vkCmdPushConstants(cmd, sLayout, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof(size), size);
        vkCmdBindVertexBuffers(cmd, 0, 1, &v.buffer, &v.offset);
        vkCmdBindIndexBuffer(cmd, i.buffer, i.offset, VK_INDEX_TYPE_UINT32);
        for (const GalaxyVrPanelBatch& b : mesh.batches) {
            auto it = sTextures.find(b.texture);
            if (it == sTextures.end() || (size_t)b.first + b.count > mesh.indices.size()) continue;
            int x0 = std::max(0, (int)lroundf(b.clip[0])), x1 = std::min((int)w, (int)lroundf(b.clip[2]));
            int y0 = std::max(0, (int)lroundf(b.clip[1])), y1 = std::min((int)h, (int)lroundf(b.clip[3]));
            if (x1 <= x0 || y1 <= y0) continue;
            VkRect2D sc{{x0, (int)h - y1}, {(uint32_t)(x1 - x0), (uint32_t)(y1 - y0)}};
            vkCmdSetScissor(cmd, 0, 1, &sc);
            VkDescriptorImageInfo ii{sSamplers[it->second.sampler], it->second.view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL};
            VkWriteDescriptorSet wd{VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET};
            wd.descriptorCount = 1;
            wd.descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER;
            wd.pImageInfo = &ii;
            vkCmdPushDescriptorSetKHR(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, sLayout, 0, 1, &wd);
            vkCmdDrawIndexed(cmd, b.count, 1, b.first, 0, 0);
        }
    }
    vkCmdEndRenderingKHR(cmd);
    toSampling(sPicture.handle);
    return sPicture.handle;
}

}  // namespace vrpanel
