// The settings panel's picture: the caller's triangles (galaxy_vr_panel_mesh),
// drawn into an image the panel's layer shows.
#pragma once

#include <stdint.h>

#include <string>
#include <vector>

#include "galaxy_vr.h"

namespace vrpanel {

struct Texture {
    uint32_t id;
    bool whole, nearest;
    int x, y, width, height, wrap;
    std::vector<uint8_t> rgba;
};

struct Mesh {
    std::vector<GalaxyVrPanelVertex> vertices;
    std::vector<uint32_t> indices;
    std::vector<GalaxyVrPanelBatch> batches;
};

// Applies the texture changes in order, then draws `mesh`.  On the render
// thread, outside any pass.  Returns the picture (0: it cannot be drawn).
uint32_t draw(const std::vector<Texture>& textures, const Mesh& mesh);

}  // namespace vrpanel
