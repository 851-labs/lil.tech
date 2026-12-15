#import "appearance.h"

// NSFont and CTFont are toll-free bridged. The caller owns the returned font.
CTFontRef lil_create_monospace_font(double size, bool bold) {
    @autoreleasepool {
        NSFontWeight weight = bold ? NSFontWeightBold : NSFontWeightRegular;
        NSFont *font = [NSFont monospacedSystemFontOfSize:size weight:weight];
        // Concurrent first use can return nil on macOS. Retry once before
        // dropping a label. A proportional fallback would misalign code.
        if (!font) font = [NSFont monospacedSystemFontOfSize:size weight:weight];
        return (__bridge_retained CTFontRef)font;
    }
}

bool lil_preview_appearance(LilAppearance *out, int32_t mode) {
    if (![NSThread isMainThread] || !out) return false;
    @autoreleasepool {
        NSAppearance *appearance = NSApplication.sharedApplication.effectiveAppearance;
        if (mode >= 0) appearance = [NSAppearance appearanceNamed:
            mode ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
        LilResolveAppearance(appearance, out);
        return true;
    }
}

static uint8_t channel(CGFloat value) {
    return (uint8_t)lround(fmin(1, fmax(0, value)) * 255);
}

void LilResolveAppearance(NSAppearance *appearance, LilAppearance *out) {
    [appearance performAsCurrentDrawingAppearance:^{
        NSArray<NSColor *> *colors = @[
            NSColor.windowBackgroundColor, NSColor.textBackgroundColor, NSColor.controlBackgroundColor,
            NSColor.labelColor, NSColor.secondaryLabelColor, NSColor.separatorColor,
            NSColor.controlAccentColor, NSColor.selectedContentBackgroundColor,
            NSColor.alternateSelectedControlTextColor, NSColor.systemBlueColor,
            NSColor.systemGreenColor, NSColor.systemOrangeColor, NSColor.systemPurpleColor,
            NSColor.systemRedColor, NSColor.systemYellowColor, NSColor.keyboardFocusIndicatorColor
        ];
        NSCAssert(colors.count == sizeof(out->colors) / sizeof(out->colors[0]), @"palette size");
        for (NSUInteger i = 0; i < colors.count; ++i) {
            NSColor *color = [colors[i] colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
            out->colors[i][0] = channel(color.redComponent);
            out->colors[i][1] = channel(color.greenComponent);
            out->colors[i][2] = channel(color.blueComponent);
            out->colors[i][3] = channel(color.alphaComponent);
        }
        out->body = [NSFont preferredFontForTextStyle:NSFontTextStyleBody options:@{}].pointSize;
        out->caption = [NSFont preferredFontForTextStyle:NSFontTextStyleCaption1 options:@{}].pointSize;
    }];
    NSAppearanceName match = [appearance bestMatchFromAppearancesWithNames:
        @[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
    out->dark = [match isEqualToString:NSAppearanceNameDarkAqua];
    out->increase_contrast = NSWorkspace.sharedWorkspace.accessibilityDisplayShouldIncreaseContrast;
    out->reduce_transparency = NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceTransparency;
}
