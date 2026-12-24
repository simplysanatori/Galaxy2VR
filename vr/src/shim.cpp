// Platform shim for libgalaxyvr.so: supplies the port_* symbols that GalaxyFrame's
// gx/ and xr/ sources expect from the host platform layer, plus the galaxy_vr_*
// C API declared in galaxy_vr.h.
#include "galaxy_vr.h"

#include <atomic>
#include <mutex>
#include <errno.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "gx/gpu.h"
#include "gx/gx_record.h"
#include "port/heap_routing.h"
#include "port/input.h"
#include "port/platform.h"
#include "port/port.h"

namespace gpu {
void recorderResetFromState(const uint8_t* tmem, size_t tmemLen, bool clearTexCache);
}

namespace {

std::atomic<const uint8_t*> gGuestMem{nullptr};
std::atomic<size_t> gGuestMemSize{0};

std::atomic<void (*)(void)> gFifoFlushCb{nullptr};
std::atomic<void (*)(int)> gIrqCb{nullptr};
std::atomic<void (*)(int)> gPauseCb{nullptr};
std::atomic<void (*)(void)> gRetraceCb{nullptr};

void (*gBootCb)(void*) = nullptr;
void* gBootData = nullptr;
void (*gEndingCb)(void) = nullptr;

std::atomic<int> gPaused{0};
std::atomic<int> gCameraInverted{0};
std::atomic<float> gCameraTurnPush{0.0f};
std::atomic<float> gCameraTurnSpeed{0.0f};
std::atomic<int64_t> gPauseRequestedAt{0};
std::atomic<int> gRealA{0};

FILE* gLogFile = nullptr;

std::mutex gPadLock;
PortPadState gPadState[4] = {};
std::atomic<int> gRumble[4] = {};

const PortDisc gDefaultDisc = {
    "SB4E01",
    "USA",
    {{"english", "UsEnglish", 1}, {"french", "UsFrench", 3}, {"spanish", "UsSpanish", 4}},
    3,
};
int gLanguageWanted = 0;

}  // namespace

#ifndef GALAXYVR_WITH_XR
std::atomic<uint32_t> gPresentedFrames{0};
extern "C" void port_headless_xrsim(const char* path, int frames, float yawDeg, float pitchDeg) {
    (void)path;
    (void)frames;
    (void)yawDeg;
    (void)pitchDeg;
}
#endif

extern "C" {

volatile uint32_t __PortGXPERegs[0x400] = {};

// ---------------------------------------------------------------------------
// Public galaxy_vr_* API
// ---------------------------------------------------------------------------
void galaxy_vr_set_guest_mem(const void* base, size_t size) {
    gGuestMem.store((const uint8_t*)base, std::memory_order_release);
    gGuestMemSize.store(size, std::memory_order_release);
}

void galaxy_vr_set_fifo_flush_cb(void (*cb)(void)) { gFifoFlushCb.store(cb, std::memory_order_release); }
void galaxy_vr_set_irq_cb(void (*cb)(int irq)) { gIrqCb.store(cb, std::memory_order_release); }
void galaxy_vr_set_pause_cb(void (*cb)(int paused)) { gPauseCb.store(cb, std::memory_order_release); }
void galaxy_vr_set_retrace_cb(void (*cb)(void)) { gRetraceCb.store(cb, std::memory_order_release); }

void galaxy_vr_use_recorder_backend(void) { gpu::useRecorderBackend(); }

size_t galaxy_vr_process_gx(const uint8_t* data, size_t len, int is_display_list) {
    return gpu::process(data, len, is_display_list != 0);
}

void galaxy_vr_end_frame(void) {
    extern void port_gx_recorder_end_frame(void);
    port_gx_recorder_end_frame();
}

void galaxy_vr_marker(uint32_t kind) {
    extern void port_gx_marker(uint32_t kind);
    port_gx_marker(kind);
}

void galaxy_vr_camera(const float* camera_33_floats) {
    extern void port_gx_camera(const float* camera);
    port_gx_camera(camera_33_floats);
}

void galaxy_vr_keep_efb_copy(uint32_t phys_or_virt_addr) {
    extern void port_gx_keep_efb_copy(const void* dst);
    port_gx_keep_efb_copy((const void*)(uintptr_t)phys_or_virt_addr);
}

void galaxy_vr_release_kept_efb_copies(void) {
    extern void port_gx_release_kept_efb_copies(void);
    port_gx_release_kept_efb_copies();
}

void galaxy_vr_reset_state_from_dff(const uint32_t* bp,
                                    const uint32_t* cp,
                                    const uint32_t* xf_mem_bits,
                                    const uint32_t* xf_regs,
                                    size_t xf_regs_count,
                                    const uint8_t* tmem,
                                    size_t tmem_len,
                                    int clear_tex_cache) {
    gpu::GpuState& g = gpu::g;
    memset(&g, 0, sizeof(g));
    g.bpMask = 0xFFFFFFu;

    // BP registers
    for (int i = 0; i < 256; i++) {
        g.bp[i] = bp[i] & 0xFFFFFFu;
    }

    // CP registers (mapped from the 256-entry CP array in FaceShip/Dolphin .dff)
    g.cp.matIndexA = cp[0x30];
    g.cp.matIndexB = cp[0x40];
    g.cp.vcdLo = cp[0x50];
    g.cp.vcdHi = cp[0x60];
    for (int i = 0; i < 8; i++) {
        g.cp.vatA[i] = cp[0x70 + i];
        g.cp.vatB[i] = cp[0x80 + i];
        g.cp.vatC[i] = cp[0x90 + i];
    }
    for (int i = 0; i < 16; i++) {
        g.cp.arrayBase[i] = cp[0xA0 + i];
        g.cp.arrayStride[i] = cp[0xB0 + i] & 0xFFu;
    }

    // XF memory (0x1000 words) & XF registers
    static_assert(sizeof(g.xf.mem) == 0x1000 * sizeof(uint32_t), "xf.mem size mismatch");
    memcpy(g.xf.mem, xf_mem_bits, 0x1000 * sizeof(uint32_t));
    size_t nregs = xf_regs_count < 0x100 ? xf_regs_count : 0x100;
    memcpy(g.xf.regs, xf_regs, nregs * sizeof(uint32_t));

    // Reset recorder caches, TMEM TLUTs, and snapshot start state.
    gpu::recorderResetFromState(tmem, tmem_len, clear_tex_cache != 0);
}

// ---------------------------------------------------------------------------
// Controllers and the XR loop
// ---------------------------------------------------------------------------
void galaxy_vr_get_pad(int chan, GalaxyVrPad* out) {
    memset(out, 0, sizeof(*out));
    if (chan < 0 || chan >= 4) return;
    PortPadState s;
    {
        std::lock_guard<std::mutex> lock(gPadLock);
        s = gPadState[chan];
    }
    out->connected = s.connected;
    out->buttons = s.buttons;
    out->stick[0] = s.stickX;
    out->stick[1] = s.stickY;
    // A spin is +-2.5 g on the remote or the Nunchuk (xr_app.cpp).
    out->shake = s.accX * s.accX > 1.0f || s.nunAccX * s.nunAccX > 1.0f;
    out->pointerValid = s.pointerValid;
    out->pointer[0] = s.pointerX;
    out->pointer[1] = s.pointerY;
    out->tilted = s.tilted;
    out->down[0] = s.downX;
    out->down[1] = s.downY;
    out->down[2] = s.downZ;
}

void galaxy_vr_set_rumble(int chan, int on) {
    if (chan >= 0 && chan < 4) gRumble[chan].store(on, std::memory_order_release);
}

int port_has_host_game(void) { return gBootCb != nullptr; }

void port_host_game_ending(void) {
    if (gEndingCb) gEndingCb();
}

#ifdef GALAXYVR_WITH_XR
void port_linux_main(const char* home, const char* gameDir, uintptr_t windowBase, size_t windowSize);
void port_xr_quit(void);
#endif

int galaxy_vr_run(const char* home, const char* game_dir, void (*boot)(void*), void* data, void (*ending)(void)) {
#ifdef GALAXYVR_WITH_XR
    gBootCb = boot;
    gBootData = data;
    gEndingCb = ending;
    port_linux_main(home, game_dir, 0, 0);
    return 0;
#else
    (void)home, (void)game_dir, (void)boot, (void)data, (void)ending;
    return 1;
#endif
}

void galaxy_vr_quit(void) {
#ifdef GALAXYVR_WITH_XR
    port_xr_quit();
#endif
}

// ---------------------------------------------------------------------------
// FIFO flush hook (called by port_gx_marker / port_gx_camera)
// ---------------------------------------------------------------------------
void __PortGXFifoFlush(void) {
    auto cb = gFifoFlushCb.load(std::memory_order_acquire);
    if (cb) {
        cb();
    }
}

// ---------------------------------------------------------------------------
// Logging
// ---------------------------------------------------------------------------
void port_log(const char* fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    fputc('\n', stderr);
    va_end(ap);

    if (gLogFile) {
        va_start(ap, fmt);
        vfprintf(gLogFile, fmt, ap);
        fputc('\n', gLogFile);
        fflush(gLogFile);
        va_end(ap);
    }
}

void port_fatal(const char* fmt, ...) {
    va_list ap;
    fprintf(stderr, "FATAL: ");
    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    fputc('\n', stderr);
    va_end(ap);
    fflush(stderr);
#ifdef _WIN32
    // The console may be gone with the process: the log has the message too.
    if (gLogFile) {
        fputs("FATAL: ", gLogFile);
        va_start(ap, fmt);
        vfprintf(gLogFile, fmt, ap);
        va_end(ap);
        fputc('\n', gLogFile);
        fflush(gLogFile);
    }
    plat::endProcess(3);
#endif
    abort();
}

void port_log_file(const char* path) {
    if (gLogFile) {
        fclose(gLogFile);
        gLogFile = nullptr;
    }
    if (path && *path) {
        gLogFile = fopen(path, "wb");
    }
}

// ---------------------------------------------------------------------------
// Memory & Heap routing
// ---------------------------------------------------------------------------
int port_use_game_heap(void) { return 0; }
int port_is_game_heap_ptr(const void* p) {
    (void)p;
    return 0;
}

void* port_host_alloc(size_t size, int align) {
    if (size == 0) size = 1;
    size_t a = align > (int)sizeof(void*) ? (size_t)align : sizeof(void*);
    // posix_memalign requires power-of-two alignment >= sizeof(void*)
    if ((a & (a - 1)) != 0) {
        size_t p = sizeof(void*);
        while (p < a) p <<= 1;
        a = p;
    }
    return plat::alignedAlloc(size, a);
}

void port_host_free(void* p) { plat::alignedFree(p); }
void port_host_alloc_scope_enter(void) {}
void port_host_alloc_scope_leave(void) {}

void* port_low_alloc(size_t size) { return port_host_alloc(size, 64); }

int port_is_game_memory(const void* p) {
    const uint8_t* base = gGuestMem.load(std::memory_order_acquire);
    size_t sz = gGuestMemSize.load(std::memory_order_acquire);
    if (!base || !sz) return 0;
    const uint8_t* u = (const uint8_t*)p;
    return (u >= base && u < base + sz) ? 1 : 0;
}

void* port_phys_to_host(uint32_t phys) {
    const uint8_t* base = gGuestMem.load(std::memory_order_acquire);
    if (!base) {
        port_fatal("port_phys_to_host(0x%08x): guest memory base not set", phys);
    }
    uint32_t masked = phys & 0x3FFFFFFFu;
    return (void*)(base + masked);
}

uint32_t port_host_to_phys(const void* p) {
    const uint8_t* base = gGuestMem.load(std::memory_order_acquire);
    if (!base || !p) return 0;
    return (uint32_t)((const uint8_t*)p - base);
}

void port_mem_set_reserved_window(uintptr_t base, size_t size) {
    (void)base;
    (void)size;
}

// ---------------------------------------------------------------------------
// Time & Threads
// ---------------------------------------------------------------------------
int64_t port_host_time_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000000000ll + (int64_t)ts.tv_nsec;
}

void port_host_sleep_ns(int64_t ns) {
    if (ns <= 0) return;
    struct timespec req;
    req.tv_sec = ns / 1000000000ll;
    req.tv_nsec = ns % 1000000000ll;
    while (nanosleep(&req, &req) == -1 && errno == EINTR) {}
}


// ---------------------------------------------------------------------------
// Pause / Retrace / IRQs / Boot stubs
// ---------------------------------------------------------------------------
void port_set_paused(int paused) {
    gPaused.store(paused ? 1 : 0, std::memory_order_release);
    auto cb = gPauseCb.load(std::memory_order_acquire);
    if (cb) cb(paused ? 1 : 0);
}

int port_is_paused(void) { return gPaused.load(std::memory_order_acquire); }

void port_vi_retrace(void) {
    auto cb = gRetraceCb.load(std::memory_order_acquire);
    if (cb) cb();
}

void port_irq_raise(int irq) {
    auto cb = gIrqCb.load(std::memory_order_acquire);
    if (cb) cb(irq);
}

void port_boot(const char* dataRoot, const char* saveRoot) {
    (void)dataRoot;
    (void)saveRoot;
    if (gBootCb) gBootCb(gBootData);
}

// ---------------------------------------------------------------------------
// Input / Camera / Skip / Disc / Language stubs (wired in Phase 5/6)
// ---------------------------------------------------------------------------
void port_input_set(int chan, const PortPadState* state) {
    if (chan >= 0 && chan < 4 && state) {
        std::lock_guard<std::mutex> lock(gPadLock);
        gPadState[chan] = *state;
    }
}

int port_input_rumble(int chan) {
    if (chan >= 0 && chan < 4) {
        return gRumble[chan].load(std::memory_order_acquire);
    }
    return 0;
}

void port_input_request_pause(void) { gPauseRequestedAt.store(port_host_time_ns(), std::memory_order_release); }

// The request lasts 1.5 s, until the game allows its menu (GalaxyFrame's wpad.cpp).
int galaxy_vr_take_pause_request(void) {
    int64_t at = gPauseRequestedAt.load(std::memory_order_acquire);
    if (at == 0 || port_host_time_ns() - at > 1500000000ll) return 0;
    return gPauseRequestedAt.compare_exchange_strong(at, 0) ? 1 : 0;
}
void galaxy_vr_discard_pause_request(void) { gPauseRequestedAt.store(0, std::memory_order_release); }
void port_input_set_camera_inverted(int inverted) { gCameraInverted.store(inverted ? 1 : 0, std::memory_order_release); }
int port_input_camera_inverted(void) { return gCameraInverted.load(std::memory_order_acquire); }
void port_input_set_camera_turn(float push, float radPerSecond) {
    gCameraTurnPush.store(push, std::memory_order_relaxed);
    gCameraTurnSpeed.store(radPerSecond, std::memory_order_relaxed);
}
int port_input_camera_turn_on(void) { return gCameraTurnSpeed.load(std::memory_order_relaxed) > 0.0f; }
// A game frame's worth, radians.
float port_input_camera_turn(void) {
    float turn = gCameraTurnPush.load(std::memory_order_relaxed) * gCameraTurnSpeed.load(std::memory_order_relaxed) / 60.0f;
    return port_input_camera_inverted() ? -turn : turn;
}

// A as the player holds it, for cutscene_skip.cpp.
void galaxy_vr_set_real_a(int held) { gRealA.store(held, std::memory_order_release); }
int port_input_real_a(void) { return gRealA.load(std::memory_order_acquire); }

const PortDisc* port_dvd_identify(const char* root) {
    (void)root;
    return &gDefaultDisc;
}
const PortDisc* port_dvd_disc(void) { return &gDefaultDisc; }

int port_language_count(void) { return gDefaultDisc.languageCount; }
const char* port_language_name(int index) {
    if (index < 0 || index >= gDefaultDisc.languageCount) return "english";
    return gDefaultDisc.languages[index].name;
}
void port_language_set(const char* name) {
    if (!name) return;
    for (int i = 0; i < gDefaultDisc.languageCount; i++) {
        if (strcmp(gDefaultDisc.languages[i].name, name) == 0) {
            gLanguageWanted = i;
            return;
        }
    }
}
int port_language_wanted(void) { return gLanguageWanted; }
int port_language_running(void) { return gLanguageWanted; }
int port_language_start(void) { return gDefaultDisc.languages[gLanguageWanted].code; }

// ---------------------------------------------------------------------------
// Perf counters (no-ops for now; wired in Phase 2/4)
// ---------------------------------------------------------------------------
void port_perf_frame_begin(void) {}
void port_perf_frame_work_done(void) {}
void port_perf_record(int64_t ns) { (void)ns; }
void port_perf_prepare(int64_t ns) { (void)ns; }
void port_perf_render(int64_t cpuNs, int64_t uploadNs) {
    (void)cpuNs;
    (void)uploadNs;
}
void port_perf_gpu_wait(int64_t ns) { (void)ns; }
void port_perf_tex_check(int64_t ns) { (void)ns; }
void port_perf_tex_decode(int64_t ns, uint64_t bytes) {
    (void)ns;
    (void)bytes;
}
void port_perf_tex_upload(int64_t ns, unsigned count, uint64_t bytes) {
    (void)ns;
    (void)count;
    (void)bytes;
}
void port_perf_programs(unsigned missed, unsigned created) {
    (void)missed;
    (void)created;
}

}  // extern "C"
