// Builds without the GLES backend (GQ_NO_GLES: Windows, where Vulkan is the
// only one): what the sources fall back to when Vulkan cannot run says so and
// stops.  The log has the reason on the line above.  Not from GalaxyFrame.
#ifdef GQ_NO_GLES

#include "gx/gpu_renderer.h"
#include "port/port.h"
#ifdef GALAXYVR_WITH_XR
#include "xr/vr_draw.h"
#include "xr/xr_gfx.h"
#endif

namespace gpu {
Renderer* createGlesRenderer() { port_fatal("Vulkan cannot be used on this PC, and there is no other renderer in this build"); }
}  // namespace gpu

#ifdef GALAXYVR_WITH_XR
namespace xrgfx {
Gfx* createGlesGfx() { port_fatal("no Vulkan for the headset's pictures, and there is no other way in this build"); }
}  // namespace xrgfx
namespace vrdraw {
Draw* createGlesDraw() { port_fatal("no Vulkan for the headset's pictures, and there is no other way in this build"); }
}  // namespace vrdraw
#endif

#endif
