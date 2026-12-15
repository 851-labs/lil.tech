#pragma once
#include <stdbool.h>
#include <stdint.h>

// RGBA bytes in sRGB, matching the Metal canvas. The entries follow
// SystemColor in src/appearance.rs. Text metrics are in window points.
typedef struct {
    uint8_t colors[16][4];
    float body, caption;
    bool dark, increase_contrast, reduce_transparency;
} LilAppearance;

bool lil_window_appearance(LilAppearance *out);
bool lil_preview_appearance(LilAppearance *out, int32_t mode);

#ifdef __OBJC__
#import <AppKit/AppKit.h>
void LilResolveAppearance(NSAppearance *appearance, LilAppearance *out);
#endif
