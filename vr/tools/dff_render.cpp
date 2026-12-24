// Gate 2 / Gate 3 standalone .dff replay & timing tool.
//
// Loads FaceShip / Dolphin FIFO logs (.dff), feeds them through GalaxyFrame's
// gpu::process() -> gx_recorder -> Vulkan vk_renderer, writes PNGs for visual
// comparison against FaceShip, and measures recording CPU + GPU frame times.
#include <algorithm>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#include <string>
#include <vector>

#include "galaxy_vr.h"
#include "gpu.h"
#include "gpu_renderer.h"
#include "gx_record.h"
#include "hd_textures.h"
#include "port/platform.h"
#include "port/port.h"
#include "vk_device.h"

extern "C" void port_headless_write_png(const char* path, const unsigned char* rgba, int w, int h);

namespace {

constexpr uint32_t kDffMagic = 0x0D01F1F0u;
constexpr uint32_t kMem1Size = 0x01800000u;
constexpr uint32_t kMem2Phys = 0x10000000u;
constexpr uint32_t kMem2Size = 0x04000000u;
constexpr size_t kGuestSpace = 0x40000000u;

struct DffUpdate {
    uint32_t at;
    uint32_t address;
    uint8_t kind;
    std::vector<uint8_t> data;
};

struct DffRecording {
    uint32_t bp[256] = {};
    uint32_t cp[256] = {};
    uint32_t xfMem[0x1000] = {};
    uint32_t xfRegs[0x58] = {};
    std::vector<uint8_t> tmem;
    std::vector<uint8_t> commands;
    std::vector<DffUpdate> updates;
};

bool readU32(const std::vector<uint8_t>& f, size_t at, uint32_t& out) {
    if (at + 4 > f.size()) return false;
    memcpy(&out, f.data() + at, 4);
    return true;
}

bool readU64(const std::vector<uint8_t>& f, size_t at, uint64_t& out) {
    if (at + 8 > f.size()) return false;
    memcpy(&out, f.data() + at, 8);
    return true;
}

bool readWords(const std::vector<uint8_t>& f, uint64_t at, size_t count, uint32_t* out) {
    if (at > f.size() || count * 4 > f.size() - at) return false;
    memcpy(out, f.data() + at, count * 4);
    return true;
}

bool loadDff(const char* path, DffRecording& rec) {
    FILE* fp = fopen(path, "rb");
    if (!fp) {
        fprintf(stderr, "dff_render: cannot open %s\n", path);
        return false;
    }
    fseek(fp, 0, SEEK_END);
    long sz = ftell(fp);
    fseek(fp, 0, SEEK_SET);
    if (sz < 192) {
        fclose(fp);
        fprintf(stderr, "dff_render: %s too small (%ld bytes)\n", path, sz);
        return false;
    }
    std::vector<uint8_t> buf((size_t)sz);
    if (fread(buf.data(), 1, (size_t)sz, fp) != (size_t)sz) {
        fclose(fp);
        fprintf(stderr, "dff_render: short read on %s\n", path);
        return false;
    }
    fclose(fp);

    uint32_t magic = 0;
    if (!readU32(buf, 0, magic) || magic != kDffMagic) {
        fprintf(stderr, "dff_render: %s bad magic 0x%08x\n", path, magic);
        return false;
    }

    uint64_t bpOff = 0, cpOff = 0, xfOff = 0, xfRegOff = 0, infoOff = 0, tmemOff = 0;
    uint32_t tmemLen = 0;
    if (!readU64(buf, 12, bpOff) || !readU64(buf, 24, cpOff) || !readU64(buf, 36, xfOff) || !readU64(buf, 48, xfRegOff) ||
        !readU64(buf, 60, infoOff) || !readU64(buf, 76, tmemOff) || !readU32(buf, 84, tmemLen)) {
        return false;
    }
    if (!readWords(buf, bpOff, 256, rec.bp) || !readWords(buf, cpOff, 256, rec.cp) || !readWords(buf, xfOff, 0x1000, rec.xfMem) ||
        !readWords(buf, xfRegOff, 0x58, rec.xfRegs)) {
        return false;
    }
    if (tmemOff > buf.size() || tmemLen > buf.size() - tmemOff) {
        return false;
    }
    rec.tmem.assign(buf.begin() + tmemOff, buf.begin() + tmemOff + tmemLen);

    uint64_t cmdOff = 0, updListOff = 0;
    uint32_t cmdLen = 0, updCount = 0;
    if (!readU64(buf, infoOff, cmdOff) || !readU32(buf, infoOff + 8, cmdLen) || !readU64(buf, infoOff + 20, updListOff) ||
        !readU32(buf, infoOff + 28, updCount)) {
        return false;
    }
    if (cmdOff > buf.size() || cmdLen > buf.size() - cmdOff) {
        return false;
    }
    rec.commands.assign(buf.begin() + cmdOff, buf.begin() + cmdOff + cmdLen);

    rec.updates.clear();
    rec.updates.reserve(updCount);
    for (uint32_t n = 0; n < updCount; n++) {
        uint64_t e = updListOff + (uint64_t)n * 24;
        uint32_t at = 0, addr = 0, dlen = 0;
        uint64_t doff = 0;
        if (!readU32(buf, e, at) || !readU32(buf, e + 4, addr) || !readU64(buf, e + 8, doff) || !readU32(buf, e + 16, dlen) ||
            e + 20 >= buf.size() || doff > buf.size() || dlen > buf.size() - doff) {
            return false;
        }
        DffUpdate u;
        u.at = at;
        u.address = addr;
        u.kind = buf[e + 20];
        u.data.assign(buf.begin() + doff, buf.begin() + doff + dlen);
        rec.updates.push_back(std::move(u));
    }
    return true;
}

bool isRam(uint32_t addr, uint32_t len) {
    uint32_t p = addr & 0x3FFFFFFFu;
    if (p <= kMem1Size && len <= kMem1Size - p) return true;
    if (p >= kMem2Phys && p <= kMem2Phys + kMem2Size && len <= (kMem2Phys + kMem2Size) - p) return true;
    return false;
}

uint8_t* allocGuestMem() {
    uint8_t* base = (uint8_t*)plat::reservePages(kGuestSpace);
    if (!base) {
        fprintf(stderr, "dff_render: no address space for the 1 GiB of guest memory\n");
        return nullptr;
    }
    if (!plat::commitPages(base, kMem1Size) || !plat::commitPages(base + kMem2Phys, kMem2Size)) {
        fprintf(stderr, "dff_render: no memory for MEM1 and MEM2\n");
        return nullptr;
    }
    return base;
}

double nowMs() {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1e3 + (double)ts.tv_nsec * 1e-6;
}

double pct(std::vector<double> v, double p) {
    if (v.empty()) return 0.0;
    std::sort(v.begin(), v.end());
    size_t idx = (size_t)((v.size() - 1) * p);
    return v[idx];
}

// Feed one .dff recording into gpu::process() -> gx_recorder and return CPU time in ms.
double recordOnce(const DffRecording& rec, uint8_t* guestBase, bool clearTexCache) {
    galaxy_vr_reset_state_from_dff(rec.bp, rec.cp, rec.xfMem, rec.xfRegs, 0x58, rec.tmem.data(), rec.tmem.size(), clearTexCache ? 1 : 0);

    // Apply all at==0 updates before starting the timer? No: in real gameplay RAM is
    // already populated when GX reads it, while mid-frame updates happen between draws.
    // Apply at==0 updates before timing, and interleave >0 updates during playback.
    size_t uIdx = 0;
    while (uIdx < rec.updates.size() && rec.updates[uIdx].at == 0) {
        const DffUpdate& u = rec.updates[uIdx++];
        if (isRam(u.address, (uint32_t)u.data.size())) {
            memcpy(guestBase + (u.address & 0x3FFFFFFFu), u.data.data(), u.data.size());
        }
    }

    double t0 = nowMs();
    size_t done = 0;
    std::vector<uint8_t> carry;
    auto feed = [&](const uint8_t* ptr, size_t len) {
        if (len == 0) return;
        if (carry.empty()) {
            size_t used = galaxy_vr_process_gx(ptr, len, 0);
            if (used < len) {
                carry.assign(ptr + used, ptr + len);
            }
        } else {
            carry.insert(carry.end(), ptr, ptr + len);
            size_t used = galaxy_vr_process_gx(carry.data(), carry.size(), 0);
            if (used >= carry.size()) {
                carry.clear();
            } else if (used > 0) {
                carry.erase(carry.begin(), carry.begin() + used);
            }
        }
    };

    for (; uIdx < rec.updates.size(); uIdx++) {
        const DffUpdate& u = rec.updates[uIdx];
        size_t target = u.at <= rec.commands.size() ? (size_t)u.at : rec.commands.size();
        if (target > done) {
            feed(rec.commands.data() + done, target - done);
            done = target;
        }
        if (isRam(u.address, (uint32_t)u.data.size())) {
            memcpy(guestBase + (u.address & 0x3FFFFFFFu), u.data.data(), u.data.size());
        }
    }
    if (done < rec.commands.size()) {
        feed(rec.commands.data() + done, rec.commands.size() - done);
    }
    galaxy_vr_end_frame();
    double dt = nowMs() - t0;
    if (!carry.empty()) {
        fprintf(stderr, "dff_render: warning: %zu trailing unparsed GX bytes\n", carry.size());
    }
    return dt;
}

std::string stemName(const std::string& path) {
    // Include parent dir + basename without .dff (e.g. island_004400) so stems don't collide.
    size_t slash = path.rfind('/');
    std::string file = (slash == std::string::npos) ? path : path.substr(slash + 1);
    std::string parent;
    if (slash != std::string::npos && slash > 0) {
        size_t pslash = path.rfind('/', slash - 1);
        parent = (pslash == std::string::npos) ? path.substr(0, slash) : path.substr(pslash + 1, slash - pslash - 1);
    }
    if (file.size() > 4 && file.substr(file.size() - 4) == ".dff") {
        file.resize(file.size() - 4);
    }
    return parent.empty() ? file : (parent + "_" + file);
}

}  // namespace

int main(int argc, char** argv) {
    int width = 1280;
    int height = 720;
    int recReps = 25;
    int gpuReps = 0;
    int stopAt = -1;
    bool twoEyes = false;
    bool compileOnly = false;
    std::string hdLib;  // HD textures on, found by the game's own code (vr/tools/hd-lib)
    int hdSize = 1024, hdMemory = 256;
    bool hdSwitch = false;  // also off and on again within a file: STEM_off.png, STEM_again.png
    std::string outDir;
    std::string cachePath = plat::temporaryFolder() + "/galaxy2_dff_spirv.bin";
    std::vector<std::string> files;

    for (int i = 1; i < argc; i++) {
        std::string a = argv[i];
        if (a == "--width" && i + 1 < argc) {
            width = atoi(argv[++i]);
        } else if (a == "--height" && i + 1 < argc) {
            height = atoi(argv[++i]);
        } else if (a == "--out-dir" && i + 1 < argc) {
            outDir = argv[++i];
        } else if (a == "--rec-reps" && i + 1 < argc) {
            recReps = atoi(argv[++i]);
        } else if (a == "--gpu-reps" && i + 1 < argc) {
            gpuReps = atoi(argv[++i]);
        } else if (a == "--stop-at" && i + 1 < argc) {
            stopAt = atoi(argv[++i]);
        } else if (a == "--two-eyes") {
            twoEyes = true;
        } else if (a == "--compile-only") {
            compileOnly = true;
        } else if (a == "--cache" && i + 1 < argc) {
            cachePath = argv[++i];
        } else if (a == "--hd" && i + 1 < argc) {
            hdLib = argv[++i];
        } else if (a == "--hd-size" && i + 1 < argc) {
            hdSize = atoi(argv[++i]);
        } else if (a == "--hd-switch") {
            hdSwitch = true;
        } else if (a == "--hd-memory" && i + 1 < argc) {
            hdMemory = atoi(argv[++i]);
        } else if (a == "-h" || a == "--help") {
            fprintf(stderr, "usage: dff_render [--width W] [--height H] [--out-dir DIR] [--rec-reps N] [--gpu-reps N] [--stop-at N] [--two-eyes] [--compile-only] [--cache PATH] [--hd LIBRARY (vr/tools/hd-lib)] [--hd-size N] [--hd-memory MB] [--hd-switch] <file.dff...>\n");
            return 0;
        } else {
            files.push_back(a);
        }
    }
    if (files.empty()) {
        fprintf(stderr, "dff_render: no .dff files given\n");
        return 1;
    }

    // Always use GalaxyFrame's Vulkan renderer.
    setenv("PETARI_GFX", "vk", 1);
    gpu::selectRenderer(nullptr);
    gpu::setShaderCachePath(cachePath.c_str());

    gpu::Renderer& r = gpu::renderer();
    if (r.api() != gpu::Api::Vulkan) {
        fprintf(stderr, "dff_render: expected Vulkan renderer, got %d\n", (int)r.api());
        return 1;
    }
    if (!r.init()) {
        fprintf(stderr, "dff_render: Vulkan renderer init failed\n");
        return 1;
    }

    uint8_t* guestBase = allocGuestMem();
    if (!guestBase) return 1;
    galaxy_vr_set_guest_mem(guestBase, kGuestSpace);
    galaxy_vr_use_recorder_backend();

    if (!hdLib.empty()) {
        std::string error = "no hd_lib_attach in it";
        void* lib = plat::openLibrary(hdLib.c_str(), &error);
        auto attach = lib ? (void (*)())plat::symbol(lib, "hd_lib_attach") : nullptr;
        if (!attach) {
            fprintf(stderr, "dff_render: %s: %s\n", hdLib.c_str(), error.c_str());
            return 1;
        }
        attach();
        galaxy_vr_set_hd_textures(1, (uint32_t)hdSize, (uint32_t)hdMemory);
    }

    if (!outDir.empty()) {
        mkdir(outDir.c_str(), 0755);
    }

    gpu::Target target0 = r.createTarget(width, height);
    gpu::Target target1{};
    if (twoEyes) {
        target1 = r.createTarget(width, height);
    }
    std::vector<uint8_t> rgba((size_t)width * height * 4);

    printf("file,draws,textures,xfb_copies,rec_cold_ms,rec_warm_med_ms,rec_warm_p95_ms,rec_warm_max_ms,prep_ms,gpu_med_ms,gpu_p95_ms,gpu_max_ms,wall_med_ms,wall_max_ms\n");
    fflush(stdout);

    int failures = 0;
    for (const std::string& path : files) {
        DffRecording rec;
        if (!loadDff(path.c_str(), rec)) {
            failures++;
            continue;
        }

        // Zero guest RAM between distinct .dff files so stale pages can't mask missing updates.
        memset(guestBase, 0, kMem1Size);
        memset(guestBase + kMem2Phys, 0, kMem2Size);

        double coldMs = recordOnce(rec, guestBase, true);
        auto frame = gpu::frameQueue().latest();
        if (!frame) {
            fprintf(stderr, "dff_render: no frame produced for %s\n", path.c_str());
            failures++;
            continue;
        }

        // Steady-state recording CPU timing (textures already cached, as in gameplay).
        std::vector<double> warmTimes;
        warmTimes.reserve((size_t)recReps);
        for (int i = 0; i < recReps; i++) {
            warmTimes.push_back(recordOnce(rec, guestBase, false));
        }
        // Keep the cleanly-recorded frame from the last pass.
        frame = gpu::frameQueue().latest();

        double tPrep0 = nowMs();
        r.setFrame(frame);
        r.finish();
        double prepMs = nowMs() - tPrep0;

        std::string stem = stemName(path);
        if (!compileOnly) {
            // HD textures are asked for by the draws that show them, and are
            // in place at a later setFrame().
            auto waitForHd = [&] {
                for (int i = 0; !hdLib.empty() && i < 2000; i++) {
                    r.render(target0, nullptr, nullptr);
                    r.finish();
                    if (i && !gpu::hd::pending()) break;
                    usleep(5000);
                    r.setFrame(frame);
                }
            };
            waitForHd();
            // Render once for PNG output (also compiles any remaining pipelines).
            gpu::gDebugStopAfterDraws = stopAt;
            r.render(target0, nullptr, nullptr);
            gpu::gDebugStopAfterDraws = -1;
            r.finish();

            if (!outDir.empty()) {
                if (!r.readPixels(target0, rgba.data())) {
                    fprintf(stderr, "dff_render: readPixels failed for %s\n", path.c_str());
                    failures++;
                } else {
                    for (size_t i = 3; i < rgba.size(); i += 4) rgba[i] = 255;
                    std::string png = outDir + "/" + stem + ".png";
                    port_headless_write_png(png.c_str(), rgba.data(), width, height);
                }
                for (int on = 0; hdSwitch && !hdLib.empty() && on < 2; on++) {
                    galaxy_vr_set_hd_textures(on, (uint32_t)hdSize, (uint32_t)hdMemory);
                    // The change is seen at the end of a frame: the next one has it.
                    recordOnce(rec, guestBase, false);
                    recordOnce(rec, guestBase, false);
                    frame = gpu::frameQueue().latest();
                    r.setFrame(frame);
                    waitForHd();
                    r.render(target0, nullptr, nullptr);
                    r.finish();
                    if (!r.readPixels(target0, rgba.data())) continue;
                    for (size_t i = 3; i < rgba.size(); i += 4) rgba[i] = 255;
                    port_headless_write_png((outDir + "/" + stem + (on ? "_again.png" : "_off.png")).c_str(), rgba.data(), width, height);
                }
            }
        }

        // Optional GPU timing loop (for Gate 3 / desktop profiling).
        double gpuMed = 0.0, gpuP95 = 0.0, gpuMax = 0.0;
        double wallMed = 0.0, wallMax = 0.0;
        if (gpuReps > 0 && !compileOnly) {
            // Warm up 400 ms so GPU clocks ramp cleanly on mobile/Frame.
            double w0 = nowMs();
            while (nowMs() - w0 < 400.0) {
                r.render(target0, nullptr, nullptr);
                if (twoEyes) r.render(target1, nullptr, nullptr);
                r.finish();
            }
            std::vector<double> gpuTimes, wallTimes;
            gpuTimes.reserve((size_t)gpuReps);
            wallTimes.reserve((size_t)gpuReps);
            for (int i = 0; i < gpuReps; i++) {
                double tStart = nowMs();
                r.render(target0, nullptr, nullptr);
                int s0 = gpu::vk::lastRenderSerial();
                int s1 = -1;
                if (twoEyes) {
                    r.render(target1, nullptr, nullptr);
                    s1 = gpu::vk::lastRenderSerial();
                }
                r.finish();
                wallTimes.push_back(nowMs() - tStart);
                double m0 = 0.0, m1 = 0.0;
                bool ok0 = gpu::vk::renderGpuMs(s0, &m0);
                bool ok1 = !twoEyes || gpu::vk::renderGpuMs(s1, &m1);
                if (ok0 && ok1) {
                    gpuTimes.push_back(m0 + m1);
                }
            }
            if (!gpuTimes.empty()) {
                gpuMed = pct(gpuTimes, 0.50);
                gpuP95 = pct(gpuTimes, 0.95);
                gpuMax = pct(gpuTimes, 1.00);
            }
            wallMed = pct(wallTimes, 0.50);
            wallMax = pct(wallTimes, 1.00);
        }

        printf("%s,%u,%zu,%u,%.3f,%.3f,%.3f,%.3f,%.2f,%.3f,%.3f,%.3f,%.3f,%.3f\n",
               stem.c_str(),
               frame->draws,
               frame->textures.size(),
               frame->xfbCopies,
               coldMs,
               pct(warmTimes, 0.50),
               pct(warmTimes, 0.95),
               pct(warmTimes, 1.00),
               prepMs,
               gpuMed,
               gpuP95,
               gpuMax,
               wallMed,
               wallMax);
        fflush(stdout);
    }

    r.destroyTarget(target0);
    if (twoEyes) r.destroyTarget(target1);
    fflush(stdout);
    fflush(stderr);
    plat::endProcess(failures ? 1 : 0);
}
