// Public C interface between FaceShip (Rust) and libgalaxyvr.so (C++).
#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Register the guest memory base (FaceShip's 1 GiB physical address space:
// MEM1 at +0x00000000 [24 MiB], MEM2 at +0x10000000 [64 MiB]).
// Any Wii address (physical, 0x8/0x9 cached, 0xC/0xD uncached) maps to
// (const uint8_t*)base + (addr & 0x3FFFFFFFu).
void galaxy_vr_set_guest_mem(const void* base, size_t size);

// Register host callbacks from FaceShip. Any callback may be NULL.
void galaxy_vr_set_fifo_flush_cb(void (*cb)(void));
void galaxy_vr_set_irq_cb(void (*cb)(int irq));
void galaxy_vr_set_pause_cb(void (*cb)(int paused));
void galaxy_vr_set_retrace_cb(void (*cb)(void));

// GX recorder entry points.
void galaxy_vr_use_recorder_backend(void);
size_t galaxy_vr_process_gx(const uint8_t* data, size_t len, int is_display_list);
void galaxy_vr_end_frame(void);
void galaxy_vr_marker(uint32_t kind);
void galaxy_vr_camera(const float* camera_33_floats);
void galaxy_vr_keep_efb_copy(uint32_t phys_or_virt_addr);
void galaxy_vr_release_kept_efb_copies(void);

// The controllers as the XR loop last read them, for the game's own controller
// read.  Buttons are WPAD_BUTTON_* bits, the stick's up is positive, the
// pointer is -1..1 across the picture (right / down positive).
typedef struct GalaxyVrPad {
    int connected;
    uint32_t buttons;
    float stick[2];
    int shake;
    int pointerValid;
    float pointer[2];
    // Which way is down from the pointing controller, when `tilted`: its right,
    // its up, and where it aims.
    int tilted;
    float down[3];
} GalaxyVrPad;
void galaxy_vr_get_pad(int chan, GalaxyVrPad* out);
void galaxy_vr_set_rumble(int chan, int on);
// The game's pause menu is to open: the player is back from SteamVR's menu, or
// has put the headset back on.  take: 1 once for each request, in its first
// 1.5 s; discard: forgets it.
int galaxy_vr_take_pause_request(void);
void galaxy_vr_discard_pause_request(void);
// Whether the player holds A, before port_skip_inject_a presses or hides it.
void galaxy_vr_set_real_a(int held);

// HD textures (vr/gx/hd_textures.h).  `find` is given each texture the game
// draws with, off the game's thread, and returns a number for its larger
// copy, or 0: the same copy has the same number.  `load` asks for that copy
// and returns at once; the answer is one galaxy_vr_hd_loaded, from any thread,
// with NULL when it cannot be read.  Pointers are good during the call.
typedef struct GalaxyVrTexture {
    uint32_t format, width, height, levels;  // as the GX registers have them
    int mipmapped;                           // drawn with a mipmap filter
    const uint8_t* data;                     // every level as it is in texture memory
    size_t size;
    const uint8_t* palette;                  // palette memory from the texture's own on
    size_t paletteSize;
    const uint8_t* rgba;                     // every level decoded
    size_t rgbaSize;
} GalaxyVrTexture;
enum {
    GALAXY_VR_HD_PAINTED = 1,     // the levels are painted: the copy has one of each
    GALAXY_VR_HD_ANY_FILTER = 2,  // may stand in for a texture read without smoothing
};
enum { GALAXY_VR_HD_RGBA8, GALAXY_VR_HD_BC1, GALAXY_VR_HD_BC2, GALAXY_VR_HD_BC3, GALAXY_VR_HD_BC7 };
typedef struct GalaxyVrHdPicture {
    uint32_t format, width, height, levels;
    int anyFilter;               // as GALAXY_VR_HD_ANY_FILTER, for the file that was read
    const uint8_t* const* data;  // each level, the largest first
    const size_t* sizes;
} GalaxyVrHdPicture;
typedef uint64_t (*GalaxyVrHdFind)(const GalaxyVrTexture* texture, uint32_t* flags);
typedef void (*GalaxyVrHdLoad)(uint64_t copy);
void galaxy_vr_set_hd_cbs(GalaxyVrHdFind find, GalaxyVrHdLoad load);
void galaxy_vr_hd_loaded(uint64_t copy, const GalaxyVrHdPicture* picture);
// As the settings hd_textures, hd_texture_size and hd_texture_memory.
void galaxy_vr_set_hd_textures(int on, uint32_t max_side, uint32_t memory_mb);

// Run the OpenXR loop on the calling thread until the session ends.  `boot`
// (with `data`) is called once, when the game may start; `ending` before the
// process ends.  Returns non-zero when built without the XR shell.
int galaxy_vr_run(const char* home, const char* game_dir, void (*boot)(void*), void* data, void (*ending)(void));

// Ask that loop to end the session (any thread).
void galaxy_vr_quit(void);

// The settings panel beside the pause menu.  The caller draws it: it is told
// what the laser does on the panel and hands back triangles.

// The settings kept by the caller, as "key = value" lines.  Before galaxy_vr_run.
void galaxy_vr_settings_set_saved(const char* lines);

typedef struct GalaxyVrSetting {
    float value, def, min, max;
} GalaxyVrSetting;
// A setting by its name in GalaxyFrame's petari_vr.ini.  Returns 0 for an unknown one.
int galaxy_vr_setting_get(const char* key, GalaxyVrSetting* out);
void galaxy_vr_setting_set(const char* key, float value);
// Takes the name of a setting changed other than by galaxy_vr_setting_set, to be saved.
// Returns 0 when there is none.
int galaxy_vr_setting_take_changed(char* key, size_t size);

typedef struct GalaxyVrPanelInput {
    uint32_t serial;  // goes up with every change
    int shown;        // the pause menu takes input
    int pointer;      // the laser is on the panel, at x, y (0..1 from its top left corner)
    float x, y;
    int click;        // A or the trigger is held, since a press on the panel
    uint32_t clicks;  // those presses so far
    float scroll;     // the view stick with the laser on the panel, -1..1, up positive
} GalaxyVrPanelInput;
// Waits up to `ms` for the serial to leave `seen`.
void galaxy_vr_panel_wait(uint32_t seen, int ms, GalaxyVrPanelInput* out);
// The laser came onto one of the panel's controls: a short haptic pulse.
void galaxy_vr_panel_tick(void);

// The panel's picture, in pixels from its top left corner.
#define GALAXY_VR_PANEL_WIDTH 2560
#define GALAXY_VR_PANEL_HEIGHT 1440

typedef struct GalaxyVrPanelVertex {
    float x, y, u, v;
    uint8_t rgba[4];  // sRGB, premultiplied
} GalaxyVrPanelVertex;
typedef struct GalaxyVrPanelBatch {
    uint32_t first, count;  // indices
    uint32_t texture;
    float clip[4];  // left, top, right, bottom
} GalaxyVrPanelBatch;
typedef struct GalaxyVrPanelTexture {
    uint32_t texture;
    int whole;                // makes the texture (again) at width x height; else a part of it
    int x, y, width, height;  // no width: the texture goes, after this picture
    int nearest, wrap;        // wrap: 0 clamped, 1 repeated, 2 mirrored
    const uint8_t* rgba;      // sRGB, premultiplied
} GalaxyVrPanelTexture;
// The panel's next picture.  Everything is copied.
void galaxy_vr_panel_mesh(const GalaxyVrPanelVertex* vertices, size_t vertex_count,
                          const uint32_t* indices, size_t index_count,
                          const GalaxyVrPanelBatch* batches, size_t batch_count,
                          const GalaxyVrPanelTexture* textures, size_t texture_count);

// Reset GX register state + TMEM TLUTs from a .dff snapshot (Gate 2/3 tool).
// bp[256], cp[256], xf_mem[0x1000] (as raw u32 bits), xf_regs[0x58], tmem[tmem_len].
void galaxy_vr_reset_state_from_dff(const uint32_t* bp,
                                    const uint32_t* cp,
                                    const uint32_t* xf_mem_bits,
                                    const uint32_t* xf_regs,
                                    size_t xf_regs_count,
                                    const uint8_t* tmem,
                                    size_t tmem_len,
                                    int clear_tex_cache);

#ifdef __cplusplus
}
#endif
