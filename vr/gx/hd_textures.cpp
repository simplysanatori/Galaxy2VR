// HD textures (hd_textures.h).
#include "hd_textures.h"

#include <math.h>
#include <string.h>

#include <atomic>
#include <mutex>
#include <unordered_map>
#include <vector>

#include "galaxy_vr.h"
#include "port/port.h"
#include "tex_decode.h"
#include "vk_mem.h"

namespace gpu {
namespace hd {

using namespace vk;

namespace {

enum State : uint32_t {
    kIdle,    // there is a copy, no draw has asked for it yet
    kAsked,   // being read
    kReady,   // uploaded, or its pixels are here: in place at the next update()
    kShown,
    kFull,    // read, but over the memory cap: asked for again once there is room
    kLeftOut, // no file after all, or too large
};

std::mutex sLock;  // sCopies, sReady, sDead
std::unordered_map<uint64_t, std::weak_ptr<Copy>> sCopies;
std::vector<std::shared_ptr<Copy>> sReady;
struct Dead {
    VkImage image;
    VkImageView view;
    Allocation mem;
};
std::vector<Dead> sDead;

std::atomic<bool> sOn{false};
std::atomic<uint32_t> sMaxSide{Settings().maxSide}, sMemoryMb{Settings().memoryMb}, sGeneration{0};
std::atomic<GalaxyVrHdFind> sFind{nullptr};
std::atomic<GalaxyVrHdLoad> sLoad{nullptr};

std::atomic<int64_t> sBytes{0};  // held or reserved by copies
std::atomic<uint32_t> sPending{0}, sShown{0}, sFull{0}, sLeftOut{0};

// Bytes a refresh uploads through the command buffer, where the GPU's driver
// cannot take block compressed images from the CPU directly.
const size_t kUploadBudget = 4u << 20;

VkFormat vkFormat(uint32_t format) {
    switch (format) {
    case GALAXY_VR_HD_RGBA8: return VK_FORMAT_R8G8B8A8_UNORM;
    case GALAXY_VR_HD_BC1: return VK_FORMAT_BC1_RGBA_UNORM_BLOCK;
    case GALAXY_VR_HD_BC2: return VK_FORMAT_BC2_UNORM_BLOCK;
    case GALAXY_VR_HD_BC3: return VK_FORMAT_BC3_UNORM_BLOCK;
    case GALAXY_VR_HD_BC7: return VK_FORMAT_BC7_UNORM_BLOCK;
    }
    return VK_FORMAT_UNDEFINED;
}

size_t levelBytes(uint32_t format, uint32_t w, uint32_t h) {
    if (format == GALAXY_VR_HD_RGBA8) return (size_t)w * h * 4;
    return (size_t)((w + 3) / 4) * ((h + 3) / 4) * (format == GALAXY_VR_HD_BC1 ? 8 : 16);
}

uint32_t levelSide(uint32_t side, uint32_t level) { return side >> level ? side >> level : 1; }

bool usable() { return deviceReady() && device().textureCompressionBC; }

}  // namespace

// One larger copy, shared by the textures with the same contents.
struct Copy {
    uint64_t id = 0;
    uint32_t width = 0, height = 0, levels = 1;  // of the game's texture
    bool painted = false;    // the game's levels differ on purpose: level n of the copy is level n of the game's
    bool anyFilter = false;  // may stand in for a texture read without smoothing
    std::atomic<uint32_t> state{kIdle};
    bool taken = false;  // a loading thread is uploading it (sLock)
    // Written by the thread that uploads it, read once it is kShown.
    uint8_t sampling = 0;
    VkFormat format = VK_FORMAT_UNDEFINED;
    VkImage image = VK_NULL_HANDLE;
    VkImageView view = VK_NULL_HANDLE;
    Allocation mem;
    uint32_t imageWidth = 0, imageHeight = 0, imageLevels = 0;
    std::vector<uint8_t> pixels;  // still to go through the command buffer
    std::vector<size_t> offsets;  // of each level in `pixels`
    int64_t bytes = 0;            // counted in sBytes; what it needs while kFull

    ~Copy() {
        uint32_t s = state.load();
        if (s == kAsked || s == kReady) sPending--;
        if (s == kShown) sShown--;
        if (s == kFull) sFull--;
        if (s == kLeftOut) sLeftOut--;
        if (s == kReady || s == kShown) sBytes -= bytes;
        std::lock_guard<std::mutex> lock(sLock);
        auto it = sCopies.find(id);
        if (it != sCopies.end() && it->second.expired()) sCopies.erase(it);
        if (image) sDead.push_back(Dead{image, view, mem});
    }
};

Settings settings() {
    Settings s;
    s.on = sOn.load();
    s.maxSide = sMaxSide.load();
    s.memoryMb = sMemoryMb.load();
    return s;
}

void setSettings(const Settings& s) {
    Settings old = settings();
    if (old.on == s.on && old.maxSide == s.maxSide && old.memoryMb == s.memoryMb) return;
    sMaxSide.store(s.maxSide);
    sMemoryMb.store(s.memoryMb);
    sOn.store(s.on);
    {
        // Copies made so far go with the textures that show them.
        std::lock_guard<std::mutex> lock(sLock);
        sCopies.clear();
    }
    if (old.on || s.on) sGeneration++;
}

uint32_t generation() { return sGeneration.load(std::memory_order_relaxed); }
uint32_t pending() { return sPending.load(); }

void decoded(TexImage& img) {
    GalaxyVrHdFind find = sFind.load();
    if (!sOn.load() || !find || !usable()) return;
    GalaxyVrTexture t{};
    t.format = img.rawFmt;
    t.width = img.width;
    t.height = img.height;
    t.levels = img.levels;
    t.mipmapped = img.rawMipmapped;
    t.data = img.raw.data();
    t.size = img.raw.size();
    t.palette = img.rawTlut.data();
    t.paletteSize = img.rawTlut.size();
    t.rgba = (const uint8_t*)img.rgba.data();
    t.rgbaSize = img.rgba.size() * 4;
    uint32_t flags = 0;
    uint64_t id = find(&t, &flags);
    if (!id) return;
    std::shared_ptr<Copy> copy;
    std::lock_guard<std::mutex> lock(sLock);
    std::weak_ptr<Copy>& known = sCopies[id];
    copy = known.lock();
    if (!copy) {
        copy = std::make_shared<Copy>();
        copy->id = id;
        copy->width = img.width;
        copy->height = img.height;
        copy->levels = img.levels;
        copy->painted = (flags & GALAXY_VR_HD_PAINTED) != 0;
        copy->anyFilter = (flags & GALAXY_VR_HD_ANY_FILTER) != 0;
        known = copy;
    }
    img.hd = std::move(copy);
}

namespace {

// Whether images of this format can be written by the CPU without a queue.
bool hostCopies(VkFormat format) {
    if (!device().hostImageCopy) return false;
    VkPhysicalDeviceImageFormatInfo2 fi{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_FORMAT_INFO_2};
    fi.format = format;
    fi.type = VK_IMAGE_TYPE_2D;
    fi.tiling = VK_IMAGE_TILING_OPTIMAL;
    fi.usage = VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_HOST_TRANSFER_BIT_EXT;
    VkImageFormatProperties2 fp{VK_STRUCTURE_TYPE_IMAGE_FORMAT_PROPERTIES_2};
    return vkGetPhysicalDeviceImageFormatProperties2(device().phys, &fi, &fp) == VK_SUCCESS;
}

// The image, and its pixels unless they have to go through the command
// buffer.  Any thread.
bool upload(Copy& c, const GalaxyVrHdPicture& p, uint32_t skip) {
    VkDevice dev = device().device;
    bool host = hostCopies(c.format);
    VkImageCreateInfo ci{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO};
    ci.imageType = VK_IMAGE_TYPE_2D;
    ci.format = c.format;
    ci.extent = {c.imageWidth, c.imageHeight, 1};
    ci.mipLevels = c.imageLevels;
    ci.arrayLayers = 1;
    ci.samples = VK_SAMPLE_COUNT_1_BIT;
    ci.tiling = VK_IMAGE_TILING_OPTIMAL;
    ci.usage = VK_IMAGE_USAGE_SAMPLED_BIT | (host ? VK_IMAGE_USAGE_HOST_TRANSFER_BIT_EXT : VK_IMAGE_USAGE_TRANSFER_DST_BIT);
    if (vkCreateImage(dev, &ci, nullptr, &c.image) != VK_SUCCESS) {
        c.image = VK_NULL_HANDLE;
        return false;
    }
    VkMemoryRequirements req;
    vkGetImageMemoryRequirements(dev, c.image, &req);
    if (!allocateMemory(req, MemUse::Device, MemCat::Texture, false, &c.mem, "hd texture") ||
        vkBindImageMemory(dev, c.image, c.mem.memory, 0) != VK_SUCCESS) {
        return false;
    }
    VkImageSubresourceRange all{VK_IMAGE_ASPECT_COLOR_BIT, 0, c.imageLevels, 0, 1};
    VkImageViewCreateInfo vci{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO};
    vci.image = c.image;
    vci.viewType = VK_IMAGE_VIEW_TYPE_2D;
    vci.format = c.format;
    vci.subresourceRange = all;
    if (vkCreateImageView(dev, &vci, nullptr, &c.view) != VK_SUCCESS) {
        c.view = VK_NULL_HANDLE;
        return false;
    }
    if (!host) {
        size_t total = 0;
        for (uint32_t l = 0; l < c.imageLevels; l++) total += (p.sizes[l + skip] + 15) & ~(size_t)15;
        c.pixels.resize(total);
        size_t at = 0;
        for (uint32_t l = 0; l < c.imageLevels; l++) {
            memcpy(c.pixels.data() + at, p.data[l + skip], p.sizes[l + skip]);
            c.offsets.push_back(at);
            at += (p.sizes[l + skip] + 15) & ~(size_t)15;
        }
        return true;
    }
    VkHostImageLayoutTransitionInfoEXT ti{VK_STRUCTURE_TYPE_HOST_IMAGE_LAYOUT_TRANSITION_INFO_EXT};
    ti.image = c.image;
    ti.oldLayout = VK_IMAGE_LAYOUT_UNDEFINED;
    ti.newLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
    ti.subresourceRange = all;
    if (vkTransitionImageLayoutEXT(dev, 1, &ti) != VK_SUCCESS) return false;
    std::vector<VkMemoryToImageCopyEXT> regions(c.imageLevels);
    for (uint32_t l = 0; l < c.imageLevels; l++) {
        regions[l] = VkMemoryToImageCopyEXT{VK_STRUCTURE_TYPE_MEMORY_TO_IMAGE_COPY_EXT};
        regions[l].pHostPointer = p.data[l + skip];
        regions[l].imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, l, 0, 1};
        regions[l].imageExtent = {levelSide(c.imageWidth, l), levelSide(c.imageHeight, l), 1};
    }
    VkCopyMemoryToImageInfoEXT copy{VK_STRUCTURE_TYPE_COPY_MEMORY_TO_IMAGE_INFO_EXT};
    copy.dstImage = c.image;
    copy.dstImageLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
    copy.regionCount = c.imageLevels;
    copy.pRegions = regions.data();
    return vkCopyMemoryToImageEXT(dev, &copy) == VK_SUCCESS;
}

// The state a read copy ends in: kReady, kFull or kLeftOut.
State take(Copy& c, const GalaxyVrHdPicture* p) {
    if (!p || !p->levels || !p->width || !p->height || !usable()) return kLeftOut;
    c.format = vkFormat(p->format);
    if (c.format == VK_FORMAT_UNDEFINED) return kLeftOut;
    for (uint32_t l = 0; l < p->levels; l++) {
        if (p->sizes[l] < levelBytes(p->format, levelSide(p->width, l), levelSide(p->height, l))) return kLeftOut;
    }
    // Too large: without its largest levels.  Where each level has its own
    // picture none can go.
    uint32_t cap = sMaxSide.load(), limit = device().props.limits.maxImageDimension2D, skip = 0;
    if (cap > limit) cap = limit;
    while (skip < p->levels && levelSide(p->width > p->height ? p->width : p->height, skip) > cap) skip++;
    if (skip >= p->levels || (c.painted && (skip || p->levels < c.levels))) return kLeftOut;
    c.imageWidth = levelSide(p->width, skip);
    c.imageHeight = levelSide(p->height, skip);
    c.imageLevels = p->levels - skip;
    c.anyFilter = p->anyFilter != 0;
    // How many levels, in eighths, the copy's largest is above the game's
    // (crates/render/src/hd.rs, lod_shift).
    float rw = (float)c.imageWidth / c.width, rh = (float)c.imageHeight / c.height;
    int shift = (int)lroundf(log2f(rw > rh ? rw : rh) * 8.0f);
    shift = shift < -63 ? -63 : shift > 63 ? 63 : shift;
    c.sampling = (uint8_t)((shift + 64) | (c.painted ? 0x80 : 0));

    int64_t need = 0;
    for (uint32_t l = skip; l < p->levels; l++) need += (int64_t)p->sizes[l];
    c.bytes = need;
    if (sBytes.fetch_add(need) + need > (int64_t)sMemoryMb.load() << 20) {
        sBytes -= need;
        return kFull;
    }
    if (!upload(c, *p, skip)) {
        sBytes -= need;
        std::lock_guard<std::mutex> lock(sLock);
        if (c.image) sDead.push_back(Dead{c.image, c.view, c.mem});
        c.image = VK_NULL_HANDLE;
        c.view = VK_NULL_HANDLE;
        c.mem = Allocation();
        return kLeftOut;
    }
    // What it takes, with the driver's alignment.
    sBytes += (int64_t)c.mem.size - need;
    c.bytes = (int64_t)c.mem.size;
    return kReady;
}

bool copyThroughQueue(Copy& c) {
    ScratchAlloc s = scratch(c.pixels.size(), 16);
    if (!s.ptr) return false;
    memcpy(s.ptr, c.pixels.data(), c.pixels.size());
    std::vector<VkBufferImageCopy> regions(c.imageLevels);
    for (uint32_t l = 0; l < c.imageLevels; l++) {
        regions[l] = VkBufferImageCopy{};
        regions[l].bufferOffset = s.offset + c.offsets[l];
        regions[l].imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, l, 0, 1};
        regions[l].imageExtent = {levelSide(c.imageWidth, l), levelSide(c.imageHeight, l), 1};
    }
    VkImageMemoryBarrier2 b{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2};
    b.dstStageMask = VK_PIPELINE_STAGE_2_ALL_TRANSFER_BIT;
    b.dstAccessMask = VK_ACCESS_2_TRANSFER_WRITE_BIT;
    b.oldLayout = VK_IMAGE_LAYOUT_UNDEFINED;
    b.newLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
    b.srcQueueFamilyIndex = b.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
    b.image = c.image;
    b.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, c.imageLevels, 0, 1};
    VkDependencyInfo di{VK_STRUCTURE_TYPE_DEPENDENCY_INFO};
    di.imageMemoryBarrierCount = 1;
    di.pImageMemoryBarriers = &b;
    VkCommandBuffer cmd = commandBuffer();
    vkCmdPipelineBarrier2KHR(cmd, &di);
    vkCmdCopyBufferToImage(cmd, s.buffer, c.image, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, c.imageLevels, regions.data());
    b.srcStageMask = b.dstStageMask;
    b.srcAccessMask = b.dstAccessMask;
    b.oldLayout = b.newLayout;
    b.dstStageMask = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT;
    b.dstAccessMask = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT;
    b.newLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
    vkCmdPipelineBarrier2KHR(cmd, &di);
    std::vector<uint8_t>().swap(c.pixels);
    return true;
}

void logUse() {
    static int64_t lastNs = 0;
    static uint64_t lastKey = 0;
    uint32_t shown = sShown.load(), full = sFull.load(), out = sLeftOut.load(), waiting = sPending.load();
    uint64_t key = ((uint64_t)shown << 40) ^ ((uint64_t)full << 20) ^ out;
    int64_t now = port_host_time_ns();
    // Once things are settled, and every 10 s while they are not.
    if (key == lastKey || now - lastNs < (waiting ? 10000000000ll : 2000000000ll)) return;
    lastKey = key;
    lastNs = now;
    port_log("hd textures: %u in use, %.1f of %u MB; %u over the memory cap, %u left out, %u being read", shown, sBytes.load() / 1048576.0,
             sMemoryMb.load(), full, out, waiting);
}

}  // namespace

void update() {
    static uint32_t saidGeneration = 0;
    uint32_t gen = generation();
    if (gen != saidGeneration) {
        saidGeneration = gen;
        static bool saidNoBc = false;
        if (sOn.load() && !usable()) {
            if (!saidNoBc) port_log("hd textures: %s has no textureCompressionBC, they stay off", device().props.deviceName);
            saidNoBc = true;
        } else {
            port_log(sOn.load() ? "hd textures: on, at most %u a side and %u MB" : "hd textures: off", sMaxSide.load(), sMemoryMb.load());
        }
    }
    std::vector<std::shared_ptr<Copy>> ready;
    std::vector<Dead> dead;
    {
        std::lock_guard<std::mutex> lock(sLock);
        dead.swap(sDead);
        size_t budget = 0, n = 0;
        while (n < sReady.size() && (!budget || budget + sReady[n]->pixels.size() <= kUploadBudget)) budget += sReady[n++]->pixels.size();
        ready.assign(sReady.begin(), sReady.begin() + (long)n);
        sReady.erase(sReady.begin(), sReady.begin() + (long)n);
    }
    for (const Dead& d : dead) {
        deferUntilDone([d] {
            if (d.view) vkDestroyImageView(device().device, d.view, nullptr);
            vkDestroyImage(device().device, d.image, nullptr);
            Allocation mem = d.mem;
            freeMemory(mem);
        });
    }
    for (const std::shared_ptr<Copy>& c : ready) {
        sPending--;
        if (!c->pixels.empty() && !copyThroughQueue(*c)) {
            std::vector<uint8_t>().swap(c->pixels);
            sBytes -= c->bytes;
            sLeftOut++;
            c->state.store(kLeftOut);  // its image goes with it
            continue;
        }
        sShown++;
        c->state.store(kShown);
    }
    if (sOn.load()) logUse();
}

uint32_t pictureUnits(const ShaderUid& uid) {
    // The shader takes a draw's depth from a texture whenever zTex is set.
    if (!sOn.load(std::memory_order_relaxed) || uid.zTex) return 0;
    uint32_t exact = 0;
    for (uint32_t s = 0; s < uid.numIndStages && s < 4; s++) exact |= 1u << ((uid.iref >> (s * 6)) & 7);
    return 0xFF & ~exact;
}

bool pick(const TexImage& img, uint32_t mode0, VkImageView* view, uint8_t* sampling) {
    Copy* c = img.hd.get();
    if (!c) return false;
    // Read without smoothing, a texture's texels are meant one by one: only
    // a picture made for it may stand in (FaceShip's Copies::Players).
    bool smoothed = (mode0 >> 4) & 1;
    uint32_t s = c->state.load(std::memory_order_acquire);
    if (s == kShown) {
        if (!smoothed && !c->anyFilter) return false;
        *view = c->view;
        *sampling = c->sampling;
        return true;
    }
    if (s == kIdle && !smoothed && !c->anyFilter) return false;
    if (s == kIdle || (s == kFull && sBytes.load() + c->bytes <= (int64_t)sMemoryMb.load() << 20)) {
        GalaxyVrHdLoad load = sLoad.load();
        if (load) {
            if (s == kFull) sFull--;
            sPending++;
            c->state.store(kAsked);
            load(c->id);
        }
    }
    return false;
}

// As levels_of_detail in crates/render/src/renderer.rs.
void adaptSampler(VkSamplerCreateInfo& sci, uint8_t sampling, bool mipFilter) {
    float extra = ((sampling & 0x7F) - 64) / 8.0f;
    if (sampling & 0x80) {
        // Level n is the game's level n, only larger.
        float limit = device().props.limits.maxSamplerLodBias;
        sci.mipLodBias = -extra < -limit ? -limit : -extra;
        return;
    }
    if (mipFilter) {
        // The game's level n is level n + extra.
        if (sci.minLod > 0.0f) sci.minLod = sci.minLod + extra > 0.0f ? sci.minLod + extra : 0.0f;
        sci.maxLod = sci.maxLod + extra > sci.minLod ? sci.maxLod + extra : sci.minLod;
    } else if (extra > 0.0f) {
        // The game has one level: from the new ones down to that.
        sci.minLod = 0.0f;
        sci.maxLod = extra;
        sci.mipmapMode = sci.minFilter == VK_FILTER_LINEAR ? VK_SAMPLER_MIPMAP_MODE_LINEAR : VK_SAMPLER_MIPMAP_MODE_NEAREST;
    }
}

}  // namespace hd
}  // namespace gpu

extern "C" void galaxy_vr_set_hd_cbs(GalaxyVrHdFind find, GalaxyVrHdLoad load) {
    gpu::hd::sLoad.store(load);
    gpu::hd::sFind.store(find);
}

extern "C" void galaxy_vr_set_hd_textures(int on, uint32_t max_side, uint32_t memory_mb) {
    gpu::hd::Settings s;
    s.on = on != 0;
    s.maxSide = max_side;
    s.memoryMb = memory_mb;
    gpu::hd::setSettings(s);
}

extern "C" void galaxy_vr_hd_loaded(uint64_t copy, const GalaxyVrHdPicture* picture) {
    using namespace gpu::hd;
    std::shared_ptr<Copy> c;
    {
        std::lock_guard<std::mutex> lock(sLock);
        auto it = sCopies.find(copy);
        if (it != sCopies.end()) c = it->second.lock();
        // Dropped meanwhile, or read twice.
        if (!c || c->state.load() != kAsked || c->taken) return;
        c->taken = true;
    }
    State s = take(*c, picture);
    if (s != kReady) {
        sPending--;
        (s == kFull ? sFull : sLeftOut)++;
    }
    std::lock_guard<std::mutex> lock(sLock);
    c->taken = false;
    c->state.store(s);
    if (s == kReady) sReady.push_back(c);
}
