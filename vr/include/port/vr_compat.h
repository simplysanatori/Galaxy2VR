// Minimal subset of GalaxyFrame's port/compat.h needed by vr/gx/ and vr/xr/.
#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

void port_gx_marker(unsigned int kind);
void port_gx_camera(const float* camera);
void port_input_use_tilt(float neutralPitchDeg);

#define PORT_GX_MARK_HUD_BEGIN 1
#define PORT_GX_MARK_HUD_END 2
#define PORT_GX_MARK_SKY_BEGIN 3
#define PORT_GX_MARK_SKY_END 4
#define PORT_GX_MARK_PLAYER_BEGIN 5
#define PORT_GX_MARK_PLAYER_END 6
#define PORT_GX_MARK_SCENE_DEPTH 7
#define PORT_GX_MARK_POINTER_BEGIN 8
#define PORT_GX_MARK_POINTER_END 9

#define PORT_GX_CAMERA_WORDS 33
#define PORT_GX_CAMERA_DIORAMA 1
#define PORT_GX_CAMERA_POINTER_UI 2
#define PORT_GX_CAMERA_PLAYER 4
#define PORT_GX_CAMERA_OCCLUDED 8
#define PORT_GX_CAMERA_GROUNDED 16
#define PORT_GX_CAMERA_CENTRE_PLAYER 32

int port_vr_cull_view(float* cameraMtx, float* tanHalfX, float* tanHalfY);
int port_vr_billboard_rot(const float* viewMtx, const float* mtx, float* rot);
void port_vr_main_view(const float* viewMtx);
int port_vr_move_axes(float* right, float* up, float* forward);
int port_vr_pointer_in_world(void);
int port_vr_pointer_ray(float* origin, float* dir);
void port_vr_pointer_reach(float distance);
void port_vr_pointer_depth(float depth);
void port_vr_pointer_touched(unsigned long long id);
void port_vr_wipe(int kind, float closed, unsigned int rgb);
int port_vr_diorama(void);
void port_vr_transit_begin(const void* host);
void port_vr_transit_end(const void* host);
const void* port_vr_transit_host(void);
void port_vr_pause_menu(int selecting);

#define PORT_SKIP_NONE 0
#define PORT_SKIP_MOVIE 1
#define PORT_SKIP_OPENING 2
#define PORT_SKIP_STARTER 3
#define PORT_SKIP_DEMO 4
#define PORT_SKIP_TALK 5
void port_skip_context(int kind);
int port_skip_take(int kind);
int port_skip_fast_forwarding(void);
int port_skip_interrupt(void);
void port_skip_scene_change(void);

int port_dvd_file_present(const char* path);
void port_input_request_pause(void);
int port_input_take_pause_request(void);
void port_input_discard_pause_request(void);
int port_input_camera_inverted(void);
int port_input_camera_turn_on(void);
float port_input_camera_turn(void);

#ifdef __cplusplus
}
#endif
