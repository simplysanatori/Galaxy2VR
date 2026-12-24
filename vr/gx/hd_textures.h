// HD textures: larger copies of the game's textures, from FaceShip's HD pack
// or the player's own texture pack.  Which file a texture's copy is in is
// worked out in Rust (game/app/src/vr/hd.rs, with crates/hd); this side
// hands it each new texture, uploads what comes back and picks the picture
// for each draw.  The game's own texture shows until the copy is there.
//
// Off by default (hd_textures in petari_vr.ini), and off on a GPU without
// textureCompressionBC.
#pragma once

#include <memory>

#include "gl_shadergen.h"
#include "gx_record.h"
#include "vk_device.h"

namespace gpu {
namespace hd {

struct Copy;

// The settings (petari_vr.ini: hd_textures, hd_texture_size and
// hd_texture_memory).  A change makes every texture anew at the next frame.
struct Settings {
    bool on = false;
    uint32_t maxSide = 1024;   // the longest side of a copy: larger ones lose their top levels
    uint32_t memoryMb = 256;   // all copies together
};
Settings settings();
void setSettings(const Settings& s);

// Goes up with each change of the settings: the recorder then lets go of
// its textures (game thread).
uint32_t generation();

// A texture was decoded and its texture memory is still there (`img.raw`):
// asks whether there is a copy.  Any thread but the game's.
void decoded(TexImage& img);

// Once a refresh, before the first eye: puts finished copies in place (so
// both eyes change together), destroys dropped ones, writes the log line.
// Rendering thread, as everything below.
void update();

// The texture units a draw reads as pictures.  Indirect offsets and depth
// values are read as numbers: those units keep the game's own texels.
// 0 with HD textures off.
uint32_t pictureUnits(const ShaderUid& uid);

// The copy to show for `img` in a unit with these mode bits (BP 0x80..), or
// false; the first call for a texture starts loading it.  `sampling` goes to
// adaptSampler: how the copy's levels lie to the game's (never 0).
bool pick(const TexImage& img, uint32_t mode0, VkImageView* view, uint8_t* sampling);
void adaptSampler(VkSamplerCreateInfo& sci, uint8_t sampling, bool mipFilter);

// Copies still being read or uploaded (dff_render waits for them).
uint32_t pending();

}  // namespace hd
}  // namespace gpu
