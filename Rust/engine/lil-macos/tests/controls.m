#import "../native/controls.h"
#import "../native/field.h"
#include <assert.h>

@interface Host : NSView @end
@implementation Host
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
@end

_Static_assert(sizeof(LilControlSpec) == 64, "Control must match Rust");

int main(void) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [app finishLaunching];
        NSRect bounds = NSMakeRect(0, 0, 500, 360);
        NSWindow *w = [[NSWindow alloc] initWithContentRect:bounds styleMask:NSWindowStyleMaskTitled
            backing:NSBackingStoreBuffered defer:NO];
        w.releasedWhenClosed = NO;
        Host *host = [[Host alloc] initWithFrame:bounds];
        w.contentView = host;
        [w makeFirstResponder:host];
        LilControls *controls = [[LilControls alloc] initWithHost:host];
        __block uint32_t last = 0, calls = 0, edits = 0;
        __block NSString *text = nil;
        controls.activate = ^BOOL(uint32_t identifier) {
            last = identifier;
            calls++;
            return YES;
        };
        controls.edit = ^(uint32_t identifier, uint32_t command, NSString *value) {
            assert(identifier == 4 && command == LilFieldChanged);
            edits++;
            text = value;
        };
        LilControlSpec items[] = {
            {.id=9, .kind=LilGlass, .x=5, .y=5, .w=455, .h=45},
            {.id=1, .kind=LilSwitch, .x=10, .y=10, .w=60, .h=32, .label="Option", .flags=LilEnabled},
            {.id=2, .kind=LilSegment, .group=2, .x=90, .y=10, .w=60, .h=32, .label="A",
                .flags=LilEnabled | LilSelected},
            {.id=3, .kind=LilSegment, .group=2, .x=150, .y=10, .w=60, .h=32, .label="B", .flags=LilEnabled},
            {.id=4, .kind=LilSearch, .x=15, .y=80, .w=260, .h=36, .label="Search", .flags=LilEnabled, .value=""},
            {.id=5, .kind=LilSymbol, .x=220, .y=10, .w=40, .h=32, .label="Pin", .symbol="pin", .flags=LilEnabled},
            {.id=5, .kind=LilContextItem, .x=5, .y=140, .w=200, .h=32, .label="Pin", .flags=LilEnabled},
        };
        const NSUInteger count = sizeof(items) / sizeof(items[0]);
        [controls update:items count:count focused:0];
        assert(!calls && !edits && controls.children.count == 4);
        NSSwitch *toggle = (NSSwitch *)controls.children[0];
        NSSegmentedControl *segments = (NSSegmentedControl *)controls.children[1];
        NSSearchField *search = (NSSearchField *)controls.children[2];
        NSButton *pin = (NSButton *)controls.children[3];
        assert([toggle isKindOfClass:NSSwitch.class] && toggle.state == NSControlStateValueOff);
        assert([segments isKindOfClass:NSSegmentedControl.class] && segments.selectedSegment == 0);
        assert([search isKindOfClass:NSSearchField.class] && [pin isKindOfClass:NSButton.class] && pin.image);
        assert([toggle sendAction:toggle.action to:toggle.target] && last == 1 && calls == 1);
        items[1].y += 50;
        items[1].flags |= LilSelected;
        [controls update:items count:count focused:2];
        assert(controls.children[0] == toggle && NSMinY(toggle.frame) >= 60);
        assert(toggle.state == NSControlStateValueOn && calls == 1);
        assert(controls.focus == segments && [controls moveSegment:1] && last == 3 && calls == 2);
        [controls update:items count:count focused:4];
        NSTextView *editor = (NSTextView *)search.currentEditor;
        assert(editor && w.firstResponder == editor && calls == 2);
        [editor insertText:@"Résumé" replacementRange:NSMakeRange(0, 0)];
        assert(edits == 1 && [text isEqual:@"Résumé"]);
        items[4].value = "Résumé";
        editor.selectedRange = NSMakeRange(1, 3);
        [controls update:items count:count focused:4];
        assert(editor == search.currentEditor && NSEqualRanges(editor.selectedRange, NSMakeRange(1,3)));
        items[4].value = "Changed";
        [controls update:items count:count focused:4];
        assert([editor.string isEqual:@"Changed"] && edits == 1 && calls == 2);
        NSMenu *menu = [controls menuAtPoint:NSMakePoint(12, 150)];
        assert(menu.numberOfItems == 1 && ![controls menuAtPoint:NSMakePoint(12, 20)]);
        [menu performActionForItemAtIndex:0];
        assert(calls == 3 && last == 5);
        [controls update:NULL count:0 focused:0];
        assert(host.subviews.count == 0 && !toggle.action && !pin.action);
        [menu performActionForItemAtIndex:0];
        assert(calls == 3 && !NSApp.active && !NSApp.keyWindow);
        [controls close];
        [w close];

        // A flipped control at the top of the content must stay there at both
        // scales. Rendering to memory cannot touch the desktop or fill the rest
        // of the underlying Metal bitmap.
        LilControlSpec button = {.id=1, .kind=LilPush, .flags=LilEnabled,
            .x=10, .y=5, .w=100, .h=32, .label="Example"};
        for (unsigned scale = 1; scale <= 2; ++scale) {
            unsigned side = 144 * scale;
            uint8_t *pixels = calloc(side * side, 4);
            assert(lil_preview_controls(&button, 1, pixels, side, side, scale, scale == 2, NULL, NULL));
            bool ink = false;
            for (unsigned y = 0; y < side; ++y) {
                for (unsigned x = 0; x < side; ++x) {
                    if (pixels[(y * side + x) * 4 + 3]) {
                        assert(y < 54 * scale);
                        ink = true;
                    }
                }
            }
            assert(ink && !NSApp.active && !NSApp.keyWindow);
            free(pixels);
        }
    }
}
