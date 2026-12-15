#import "controls.h"
#import "editor.h"

// A local bitmap can capture the controls and the text system. Backdrop
// refraction and active-window highlights need the window server.
@interface LilPreview : NSView
@end
@implementation LilPreview
- (BOOL)isFlipped { return YES; }
@end

bool lil_preview_controls(const LilControlSpec *items, size_t count, uint8_t *pixels,
                          uint32_t width, uint32_t height, uint32_t scale, bool dark,
                          const float *editor_bounds, const char *document) {
    if (![NSThread isMainThread] || !pixels || (scale != 1 && scale != 2)) return false;
    @autoreleasepool {
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef bitmap = CGBitmapContextCreate(pixels, width, height, 8, (size_t)width * 4,
            space, kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
        CGColorSpaceRelease(space);
        if (!bitmap) return false;
        CGContextScaleCTM(bitmap, scale, scale);
        NSRect rect = NSMakeRect(0, 0, (CGFloat)width / scale, (CGFloat)height / scale);
        [NSApplication sharedApplication];
        NSWindow *window = [[NSWindow alloc] initWithContentRect:rect
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:YES];
        window.releasedWhenClosed = NO;
        window.appearance = [NSAppearance appearanceNamed:dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
        LilPreview *host = [[LilPreview alloc] initWithFrame:rect];
        window.contentView = host;
        [window.effectiveAppearance performAsCurrentDrawingAppearance:^{
            LilControls *controls = [[LilControls alloc] initWithHost:host];
            [controls update:items count:count focused:0];
            // Without a live backdrop a glass button can lose its symbol.
            for (NSControl *control in controls.children) {
                if ([control isKindOfClass:NSButton.class] && [(NSButton *)control image]) {
                    ((NSButton *)control).bezelStyle = NSBezelStylePush;
                }
            }
            LilEditor *editor = nil;
            if (document) {
                NSRect frame = NSMakeRect(editor_bounds[0], editor_bounds[1], editor_bounds[2], editor_bounds[3]);
                editor = [[LilEditor alloc] initWithFrame:frame
                    text:[NSString stringWithUTF8String:document] onChange:nil];
                [editor useSystemStyle];
                [host addSubview:editor];
            }
            [host layoutSubtreeIfNeeded];
            NSGraphicsContext *graphics = [NSGraphicsContext graphicsContextWithCGContext:bitmap flipped:NO];
            [host displayRectIgnoringOpacity:host.bounds inContext:graphics];
            [editor close];
            [controls close];
        }];
        [window close];
        CGContextRelease(bitmap);
        return true;
    }
}
