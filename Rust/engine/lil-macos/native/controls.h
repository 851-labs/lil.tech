#pragma once
#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

// Keep in sync with controls.rs. All inputs are borrowed until return.
// Segments of a single group must be contiguous and share the group ID.
// Menu rows use group for their owner. Children follow a LilMenuSubmenu
// at depth + 1 with the same owner and bounds. The root depth is zero.
enum {
    LilPush = 1, LilProminent, LilSymbol, LilSwitch, LilSegment, LilSearch,
    LilFlexible, LilContextItem, LilGlass, LilImage,
    LilMenuAction, LilMenuCheck, LilMenuMixed, LilMenuRadio,
    LilMenuSeparator, LilMenuHeader, LilMenuSubmenu
};
enum {
    LilEnabled = 1, LilSelected = 2, LilGray = 4, LilOrange = 8, LilAccent = 16,
    LilDestructive = 32, LilHasClip = 64
};
typedef struct {
    uint32_t kind, id, group, flags;
    float x, y, w, h, size;
    uint32_t depth;
    const char *label, *symbol, *value;
    float clip[4]; // Enclosing viewport, in the same window points as the slot.
} LilControlSpec;

void lil_window_controls(const LilControlSpec *items, size_t count, uint32_t focused);
// With a document, editor_bounds contains two rectangles in window points:
// the full frame followed by the visible area, each as x, y, width, height.
bool lil_preview_controls(const LilControlSpec *items, size_t count, uint8_t *pixels,
                          uint32_t width, uint32_t height, uint32_t scale, bool dark,
                          const float *editor_bounds, const char *document);

#ifdef __OBJC__
#import <AppKit/AppKit.h>

// Clip a full-sized child without changing its coordinate system, editor
// or first responder when it crosses the edge of a scrollable area.
@interface LilViewport : NSView
- (void)applyClip:(NSRect)clip;
@end

BOOL LilVisibleAtScreenPoint(NSView *view, NSPoint screen);

@interface LilControls : NSObject
- (instancetype)initWithHost:(NSView *)host;
@property (nonatomic, copy) BOOL (^activate)(uint32_t identifier);
@property (nonatomic, copy) void (^edit)(uint32_t identifier, uint32_t command, NSString *value);
@property (nonatomic, copy) BOOL (^tab)(BOOL reverse);
@property (nonatomic, readonly) NSArray<NSControl *> *children;
@property (nonatomic, readonly) NSControl *focus;
@property (nonatomic, readonly) BOOL composing;
// While handling input, update responders and values without moving them
// relative to the last presented Metal scene. The next frame supplies layout.
@property (nonatomic) BOOL deferPlacement;
- (void)update:(const LilControlSpec *)items count:(size_t)count focused:(uint32_t)focused;
- (NSMenu *)menuAtPoint:(NSPoint)point;
- (BOOL)moveSegment:(NSInteger)step;
- (void)close;
@end
#endif
