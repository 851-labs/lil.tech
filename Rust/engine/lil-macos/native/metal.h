#pragma once

#include <stddef.h>
#include <stdint.h>

// Each rectangle is x, y, width, height from the upper left. Positions and
// lengths are points. Text uses mask and stroke as pixel rectangles in the
// R8 coverage and optional premultiplied RGBA8 color atlases respectively.
typedef struct {
    float bounds[4];
    float clip[4];
    float fill[4];   // Straight RGBA in [0, 1].
    float stroke[4];
    float mask[4];   // Set width and height to zero for a solid quad.
    float shape[4];  // Radius, inside border, icon ID (zero for rectangles), icon stroke width.
} LilMetalQuad;

// Borrow an id<MTLDevice> or pass NULL for the default GPU. The returned
// renderer is owned by the caller. Serialize its use and destroy it once.
void *lil_metal_create(void *device, char *error, size_t error_capacity);
// Borrow the renderer's device for the window's CAMetalLayer.
void *lil_metal_device(void *renderer);
void lil_metal_destroy(void *renderer);

// Draw in array order over transparent black. All inputs are borrowed for
// this call. Each atlas is tightly packed, top row first. Pass height zero if
// unused, or a NULL pointer with the previous size to reuse its GPU copy.
// Present a BGRA8Unorm id<CAMetalDrawable> in the caller's Core Animation
// transaction after the GPU work is scheduled. No readback or completion wait.
// For NULL, wait and write width_px * height_px * 4 premultiplied BGRA bytes.
// Return 1 on success, 0 with a NUL-terminated error message on failure.
int lil_metal_draw(void *renderer, void *drawable, uint32_t width_px, uint32_t height_px,
                   float scale, const LilMetalQuad *quads, size_t count,
                   const uint8_t *atlas, uint32_t atlas_width, uint32_t atlas_height,
                   const uint8_t *color, uint32_t color_width, uint32_t color_height,
                   uint8_t *bgra, char *error, size_t error_capacity);
