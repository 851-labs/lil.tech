#import <AppKit/AppKit.h>

// The app supplies names from the installed system. No symbol assets are
// embedded in the executable. The shader applies the tint at draw time.
bool lil_symbol_mask(const char *name, uint8_t weight, float points, uint8_t *pixels, uint32_t side) {
    @autoreleasepool {
        if (!name || !*name) return false;
        NSImage *symbol = [NSImage imageWithSystemSymbolName:[NSString stringWithUTF8String:name]
                                  accessibilityDescription:nil];
        if (!symbol || !pixels) return symbol != nil;
        const NSFontWeight weights[] = {
            NSFontWeightUltraLight, NSFontWeightThin, NSFontWeightLight,
            NSFontWeightRegular, NSFontWeightMedium, NSFontWeightSemibold,
            NSFontWeightBold, NSFontWeightHeavy, NSFontWeightBlack,
        };
        if (weight >= sizeof(weights) / sizeof(*weights) || !side || !isfinite(points) || points <= 0)
            return false;
        NSImageSymbolConfiguration *metrics = [NSImageSymbolConfiguration
            configurationWithPointSize:points weight:weights[weight]];
        symbol = [symbol imageWithSymbolConfiguration:[metrics configurationByApplyingConfiguration:
            NSImageSymbolConfiguration.configurationPreferringMonochrome]];
        NSSize size = symbol.size;
        if (size.width <= 0 || size.height <= 0) return false;
        CGFloat fit = side / MAX(size.width, size.height);
        CGFloat w = size.width * fit, h = size.height * fit;
        // NSImage draws template symbols into an RGB context. Extract the
        // alpha channel once so changing a row's tint costs no new raster.
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef ctx = CGBitmapContextCreate(NULL, side, side, 8, (size_t)side * 4, space,
            kCGBitmapByteOrder32Big | kCGImageAlphaPremultipliedLast);
        CGColorSpaceRelease(space);
        if (!ctx) return false;
        CGContextClearRect(ctx, CGRectMake(0, 0, side, side));
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:NO];
        [symbol drawInRect:NSMakeRect((side-w)/2, (side-h)/2, w, h)
                  fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1];
        [NSGraphicsContext restoreGraphicsState];
        const uint8_t *rgba = CGBitmapContextGetData(ctx);
        bool visible = false;
        for (size_t i = 0; i < (size_t)side * side; ++i) {
            pixels[i] = rgba[i * 4 + 3];
            visible |= pixels[i] > 0;
        }
        CGContextRelease(ctx);
        return visible;
    }
}
