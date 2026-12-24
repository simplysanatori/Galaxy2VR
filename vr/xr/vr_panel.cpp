// The settings panel beside the pause menu: where it stands, the laser on it,
// its layer, and the settings by name.  The picture is FaceShip's (egui, in
// the game's own look), made on a thread of the caller's: it waits for what
// the laser does (galaxy_vr_panel_wait) and hands back triangles
// (galaxy_vr_panel_mesh).  Takes the place of GalaxyFrame's vr_settings.cpp.
#include "vr_panel.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <mutex>
#include <utility>

#include "port/platform.h"
#include "port/port.h"
#include "vr_renderer.h"

namespace {

const int kTexW = GALAXY_VR_PANEL_WIDTH, kTexH = GALAXY_VR_PANEL_HEIGHT;
const float kWidthM = 1.2f, kHeightM = kWidthM * kTexH / kTexW;
// Right of the game's picture, turned to face the player's starting head
// position.  GalaxyFrame's panel is 0.58 m wide with its left edge 36 degrees
// to the right; the edge is still there, the middle 63 degrees.
const xm::Vec3 kCenter{1.023f, -0.2f, -0.5145f};

xm::Vec3 sNormal, sRight, sUp;
xm::Mat4 sModel = xm::Mat4::identity();
bool sReady = false;

std::atomic<int> sMenuSelecting{0};
std::atomic<int64_t> sMenuReportedAt{0};

// The render and input thread's own.
float sAlpha = 0.0f, sShownAlpha = 0.0f;
int64_t sLastUpdateNs = 0;
bool sClickDown = false, sOwnsClick = false;
uint32_t sPicture = 0;
bool sPictureNew = false;

std::atomic<bool> sTick{false};

// Shared with the caller's thread.
std::mutex sLock;
std::condition_variable sWake;
GalaxyVrPanelInput sInput{};
vrpanel::Mesh sMesh;
std::vector<vrpanel::Texture> sTextures;  // in order, to apply before the mesh
std::vector<vrpanel::Texture> sGoing;     // the mesh still uses these
bool sMeshNew = false;
std::vector<std::pair<std::string, float>> sWanted;  // settings to set
std::vector<std::string> sChanged;                   // settings changed here
std::string sSaved;
bool sHaveSaved = false;

void setupPose() {
    sNormal = xm::normalize(kCenter * -1.0f);
    sRight = xm::normalize(xm::cross(xm::Vec3{0.0f, 1.0f, 0.0f}, sNormal));
    sUp = xm::cross(sNormal, sRight);
    xm::Vec3 axes[3] = {sRight * kWidthM, sUp * kHeightM, sNormal};
    for (int c = 0; c < 3; c++) {
        sModel.at(0, c) = axes[c].x;
        sModel.at(1, c) = axes[c].y;
        sModel.at(2, c) = axes[c].z;
    }
    sModel.at(0, 3) = kCenter.x;
    sModel.at(1, 3) = kCenter.y;
    sModel.at(2, 3) = kCenter.z;
}

// The settings the panel asked for, on the thread that reads them.
void takeWanted() {
    std::vector<std::pair<std::string, float>> wanted;
    {
        std::lock_guard<std::mutex> lock(sLock);
        wanted.swap(sWanted);
    }
    for (const auto& w : wanted) {
        const vr::Setting* s = vr::findSetting(w.first.c_str());
        if (!s) continue;
        float before = s->get();
        s->set(fminf(s->max, fmaxf(s->min, w.second)));
        port_log("vr settings: %s = %g (was %g)", s->key, s->get(), before);
    }
}

}  // namespace

extern "C" {

void port_vr_pause_menu(int selecting) {
    sMenuSelecting.store(selecting);
    sMenuReportedAt.store(port_host_time_ns());
}

void galaxy_vr_settings_set_saved(const char* lines) {
    std::lock_guard<std::mutex> lock(sLock);
    sSaved = lines ? lines : "";
    sHaveSaved = true;
}

int galaxy_vr_setting_get(const char* key, GalaxyVrSetting* out) {
    // What the panel's tooltips tell.
    const float now = !strcmp(key, "now_eye_scale") ? vr::renderScale()
                      : !strcmp(key, "now_screen_scale") ? vr::screenPictureScale()
                      : !strcmp(key, "now_eye_width") ? (float)vr::recommendedEyeWidth() : -1.0f;
    if (now >= 0.0f) {
        *out = {now, now, now, now};
        return 1;
    }
    std::lock_guard<std::mutex> lock(sLock);
    const vr::Setting* s = vr::findSetting(key);
    if (!s) return 0;
    *out = {s->get(), s->def, s->min, s->max};
    for (const auto& w : sWanted) {
        if (w.first == key) out->value = fminf(s->max, fmaxf(s->min, w.second));
    }
    return 1;
}

void galaxy_vr_setting_set(const char* key, float value) {
    std::lock_guard<std::mutex> lock(sLock);
    sWanted.emplace_back(key, value);
}

int galaxy_vr_setting_take_changed(char* key, size_t size) {
    std::lock_guard<std::mutex> lock(sLock);
    if (sChanged.empty()) return 0;
    snprintf(key, size, "%s", sChanged.back().c_str());
    sChanged.pop_back();
    return 1;
}

void galaxy_vr_panel_wait(uint32_t seen, int ms, GalaxyVrPanelInput* out) {
    std::unique_lock<std::mutex> lock(sLock);
    sWake.wait_for(lock, std::chrono::milliseconds(ms), [&] { return sInput.serial != seen; });
    *out = sInput;
}

void galaxy_vr_panel_tick(void) { sTick.store(true); }

void galaxy_vr_panel_mesh(const GalaxyVrPanelVertex* vertices, size_t vertex_count, const uint32_t* indices, size_t index_count,
                          const GalaxyVrPanelBatch* batches, size_t batch_count, const GalaxyVrPanelTexture* textures, size_t texture_count) {
    vrpanel::Mesh mesh;
    mesh.vertices.assign(vertices, vertices + vertex_count);
    mesh.indices.assign(indices, indices + index_count);
    mesh.batches.assign(batches, batches + batch_count);
    std::vector<vrpanel::Texture> set, going;
    for (size_t i = 0; i < texture_count; i++) {
        const GalaxyVrPanelTexture& t = textures[i];
        vrpanel::Texture copy{t.texture, t.whole != 0, t.nearest != 0, t.x, t.y, t.width, t.height, t.wrap, {}};
        if (t.width > 0 && t.height > 0) copy.rgba.assign(t.rgba, t.rgba + (size_t)t.width * t.height * 4);
        (t.width > 0 ? set : going).push_back(std::move(copy));
    }
    std::lock_guard<std::mutex> lock(sLock);
    // The last picture's are done with, drawn or not.
    for (auto& t : sGoing) sTextures.push_back(std::move(t));
    for (auto& t : set) sTextures.push_back(std::move(t));
    sGoing = std::move(going);
    sMesh = std::move(mesh);
    sMeshNew = true;
}

}  // extern "C"

namespace vr {

FILE* openSettings(const char* path) {
    std::lock_guard<std::mutex> lock(sLock);
    if (!sHaveSaved) return fopen(path, "r");
    return sSaved.empty() ? nullptr : plat::openMemory(sSaved.data(), sSaved.size());
}

void saveGamePath(const std::string&) {}  // the caller knows where the game is

void saveSetting(const char* key) {
    std::lock_guard<std::mutex> lock(sLock);
    for (const std::string& k : sChanged) {
        if (k == key) return;
    }
    sChanged.push_back(key);
}

void settingsInit(const char*) {
    setupPose();
    sReady = true;
}

float settingsPointer(xm::Vec3 origin, xm::Vec3 dir, bool clickDown) {
    takeWanted();
    int64_t now = port_host_time_ns();
    float dt = sLastUpdateNs ? fminf(0.1f, (now - sLastUpdateNs) / 1e9f) : 0.0f;
    sLastUpdateNs = now;
    // Shown while the pause menu takes input (reported each game frame).
    // SB4_VR_PANEL=1: always, to work on it without a level.
    static const bool sAlways = getenv("SB4_VR_PANEL") && atoi(getenv("SB4_VR_PANEL"));
    bool wanted = sReady && (sAlways || (sMenuSelecting.load() && now - sMenuReportedAt.load() < 250000000));
    sAlpha = wanted ? fminf(1.0f, sAlpha + dt / 0.15f) : fmaxf(0.0f, sAlpha - dt / 0.12f);

    float hitT = 0.0f, u = 0.0f, v = 0.0f;
    float dn = xm::dot(dir, sNormal);
    if (wanted && dn < -1e-4f) {
        float t = xm::dot(kCenter - origin, sNormal) / dn;
        xm::Vec3 p = origin + dir * t - kCenter;
        u = xm::dot(p, sRight) / kWidthM + 0.5f;
        v = 0.5f - xm::dot(p, sUp) / kHeightM;
        if (t > 0.0f && u >= 0.0f && u <= 1.0f && v >= 0.0f && v <= 1.0f) hitT = t;
    }
    // A click (A or the trigger) made on the panel belongs to it until
    // released; one that started elsewhere stays the game's.
    bool pressed = clickDown && !sClickDown && hitT > 0.0f;
    if (pressed) sOwnsClick = true;
    if (!clickDown) sOwnsClick = false;
    sClickDown = clickDown;
    {
        std::lock_guard<std::mutex> lock(sLock);
        GalaxyVrPanelInput in = sInput;
        in.shown = wanted;
        in.pointer = hitT > 0.0f;
        if (in.pointer) in.x = u, in.y = v;
        in.click = sOwnsClick;
        in.clicks += pressed;
        if (!in.pointer) in.scroll = 0.0f;
        if (in.shown != sInput.shown) port_log("vr settings: panel %s", wanted ? "shown" : "hidden");
        if (in.pointer != sInput.pointer) port_log("vr settings: pointer %s the panel", in.pointer ? "on" : "off");
        if (pressed) port_log("vr settings: click at %.0f,%.0f", u * kTexW, v * kTexH);
        if (memcmp(&in, &sInput, sizeof(in))) {
            in.serial++;
            sInput = in;
            sWake.notify_all();
        }
    }
    return hitT;
}

bool settingsScroll(float y) {
    std::lock_guard<std::mutex> lock(sLock);
    if (!sInput.shown || !sInput.pointer) return false;
    float scroll = fabsf(y) < 0.2f ? 0.0f : y;
    if (scroll != sInput.scroll) {
        sInput.scroll = scroll;
        sInput.serial++;
        sWake.notify_all();
    }
    return true;
}

bool settingsOwnsClick() { return sOwnsClick; }

bool settingsShown() { return sReady && sPicture && sAlpha > 0.0f; }

void settingsRender() {
    std::vector<vrpanel::Texture> textures;
    vrpanel::Mesh mesh;
    {
        std::lock_guard<std::mutex> lock(sLock);
        if (!sMeshNew) return;
        sMeshNew = false;
        textures.swap(sTextures);
        std::swap(mesh, sMesh);
    }
    sPicture = vrpanel::draw(textures, mesh);
    sPictureNew = true;
}

void settingsLayerSize(int* width, int* height) {
    *width = kTexW;
    *height = kTexH;
}

UiLayer settingsLayer() {
    UiLayer l;
    l.visible = settingsShown();
    l.changed = l.visible && (sPictureNew || sAlpha != sShownAlpha);
    xm::Mat4 basis = xm::Mat4::identity();
    xm::Vec3 axes[3] = {sRight, sUp, sNormal};
    for (int c = 0; c < 3; c++) {
        basis.at(0, c) = axes[c].x;
        basis.at(1, c) = axes[c].y;
        basis.at(2, c) = axes[c].z;
    }
    l.orientation = xm::quatFromMatrix(basis);
    l.position = kCenter;
    l.width = kWidthM;
    l.height = kHeightM;
    return l;
}

void settingsDrawLayer() {
    if (!sPicture) return;
    drawOverlayQuad(sPicture, xm::scale(2.0f), sAlpha);
    sPictureNew = false;
    sShownAlpha = sAlpha;
}

bool settingsTakeTick() { return sTick.exchange(false); }

void settingsDraw(const xm::Mat4& viewProj) {
    if (settingsShown()) drawOverlayQuad(sPicture, viewProj * sModel, sAlpha);
}

}  // namespace vr
