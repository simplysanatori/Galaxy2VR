// Test tool: the diorama's rig over a recorded game camera (SB4_VR_CAMERA_DUMP, game/app/src/vr/scene.rs), without
// a headset or a game: what the rig and the comfort vignette do after each landing.
//   g++ -O2 -std=c++17 -Ivr/include -include port/vr_compat.h vr/tools/rig_replay.cpp vr/xr/vr_rig.cpp -o rig_replay && ./rig_replay FILE [frames] [stall]
// stall: in the flight or scene before a landing the rig only gets every that many records, as when frames take that long.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../xr/vr_rig.h"

struct Record {
    uint32_t frame;
    float words[33], eye[3], hits[2];
};

int main(int argc, char** argv) {
    FILE* f = argc > 1 ? fopen(argv[1], "rb") : nullptr;
    if (!f) return 1;
    const int after = argc > 2 ? atoi(argv[2]) : 240, stall = argc > 3 ? atoi(argv[3]) : 0;
    vr::RigState rig;
    vr::RigParams params;
    float vignette = 0.0f;
    int since = -1;  // refreshes after a landing
    int seen = 0;    // with the vignette
    uint32_t last = 0, landed = 0;
    xm::Vec3 facing{};
    Record r;
    while (fread(&r, sizeof(r), 1, f) == 1) {
        uint32_t flags;
        memcpy(&flags, &r.words[25], 4);
        gpu::CameraInfo cam{};
        cam.valid = true;
        memcpy(cam.view, r.words, sizeof(cam.view));
        memcpy(cam.watch, r.words + 15, 12);
        memcpy(cam.watchUp, r.words + 21, 12);
        memcpy(cam.player, r.words + 27, 12);
        memcpy(cam.playerUp, r.words + 30, 12);
        cam.flags = flags;
        if (flags & vr::kCameraTransit) memcpy(cam.watchUp, r.words + 4, 12);  // (older records have the pose's)
        const bool diorama = flags & 1;
        if (!diorama || r.frame > last + 60) rig.valid = false;
        last = r.frame;
        if (!diorama) continue;
        const bool scene = (flags & vr::kCameraTransit) && since < 0;
        if (stall > 1 && scene && r.frame % stall) continue;
        const float dt = stall > 1 && scene ? fminf(0.1f, stall / 60.0f) : 1.0f / 60.0f;  // (at most 0.1: vr_game.cpp)
        const bool was = rig.inTransit;
        rig.tiltOn = true;
        vr::updateRig(rig, params, cam, dt);
        const float rate = rig.turnRate;
        const float want = rate > 0.02f ? 0.3f + 0.2f * fminf(1.0f, rate) : 0.0f;  // vr_game.cpp
        vignette += (want - vignette) * fminf(1.0f, (want > vignette ? 12.0f : 4.0f) / 60.0f);
        if (was && !rig.inTransit) {
            since = 0;
            seen = 0;
            landed = r.frame;
        }
        if (since < 0) continue;
        if (vignette > 0.02f) seen = since;
        if (since == 3) facing = rig.forward;
        if (since < 4 || since % 15 == 0 || rig.snapped) {
            xm::Vec3 up = xm::normalize(xm::Vec3{cam.playerUp[0], cam.playerUp[1], cam.playerUp[2]});
            xm::Vec3 mario{cam.player[0], cam.player[1], cam.player[2]};
            xm::Vec3 d = vr::stageToWorld(rig, params, {0, 0, 0}) - mario, real = xm::Vec3{r.eye[0], r.eye[1], r.eye[2]} - mario;
            auto over = [&](xm::Vec3 v) { return asinf(xm::dot(v, up) / fmaxf(1.0f, xm::length(v))) * 57.29578f; };
            printf("%u +%d: eye %.0f from him, %.1f deg over his horizon (game run %.1f), up %.1f deg from his, pitch %.1f+%.1f, rate %.2f, vignette %.2f%s%s%s; ray to him %.2f, from him %.2f\n",
                   r.frame, since, xm::length(d), over(d), over(real), acosf(fminf(1.0f, xm::dot(rig.up, up))) * 57.29578f, rig.pitch * 57.29578f,
                   rig.transitPitch * 57.29578f, rate, vignette, rig.settle ? ", settling" : "", rig.floorLeft > 0.0f ? ", floor" : "",
                   rig.snapped ? ", SNAPPED" : "", r.hits[0], r.hits[1]);
        }
        if (++since > after) {
            printf("%u: vignette until +%d, facing %.2f %.2f %.2f\n\n", landed, seen, facing.x, facing.y, facing.z);
            since = -1;
        }
    }
    return 0;
}
