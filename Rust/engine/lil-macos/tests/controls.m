#import "../native/controls.h"
#import "../native/field.h"
#include <assert.h>

@interface Host : NSView @end
@implementation Host
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
@end

_Static_assert(sizeof(LilControlSpec) == 64, "Control must match Rust");

static BOOL command(NSWindow *w, NSString *key, unsigned short code, BOOL shift) {
    NSEventModifierFlags flags = NSEventModifierFlagCommand | (shift ? NSEventModifierFlagShift : 0);
    return [w performKeyEquivalent:[NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:flags timestamp:4 windowNumber:w.windowNumber context:nil
        characters:key charactersIgnoringModifiers:key isARepeat:NO keyCode:code]];
}

// Observe actual property writes, including setters that assign the same
// value and would otherwise be invisible after a frame.
@interface Writes : NSObject
@property NSUInteger count;
@end
@implementation Writes
- (void)observeValueForKeyPath:(NSString *)key ofObject:(id)object
    change:(NSDictionary *)change context:(void *)context {
    ++_count;
}
@end

// Check a translucent part of the key away from the title. Only the
// hidden test window changes its drawing appearance.
static void keyAppearance(NSButton *key) {
    NSWindow *window = key.window;
    NSAppearance *saved = window.appearance;
    for (NSAppearanceName name in @[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]) {
        window.appearance = [NSAppearance appearanceNamed:name];
        [window.effectiveAppearance performAsCurrentDrawingAppearance:^{
            NSBitmapImageRep *bitmap = [key bitmapImageRepForCachingDisplayInRect:key.bounds];
            [key cacheDisplayInRect:key.bounds toBitmapImageRep:bitmap];
            NSColor *pixel = [[bitmap colorAtX:bitmap.pixelsWide / 2 y:bitmap.pixelsHigh / 6]
                colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
            assert(pixel.alphaComponent > 0);
            assert((pixel.redComponent > 0.5) == [name isEqual:NSAppearanceNameDarkAqua]);
        }];
    }
    window.appearance = saved;
}

static void stableFrames(LilControls *controls, LilControlSpec *items, NSUInteger count, NSImageView *image) {
    NSButton *pin = (NSButton *)controls.children[3];
    NSButton *key = (NSButton *)controls.children[4];
    assert(image.enabled && [image.contentTintColor isEqual:NSColor.secondaryLabelColor]);
    assert(!image.isAccessibilityElement && ![controls.children containsObject:image]);
    assert(![image hitTest:NSMakePoint(NSMidX(image.frame), NSMidY(image.frame))]);
    [controls update:items count:count focused:7];
    assert(!controls.focus && !image.target && !image.action);
    keyAppearance(key);
    Writes *writes = [Writes new];
    NSArray *observed = @[@[controls.children[0], @"state"], @[controls.children[1], @"selectedSegment"],
        @[controls.children[1], @"segmentDistribution"], @[controls.children[2], @"placeholderString"],
        @[pin, @"title"], @[pin, @"image"], @[image, @"image"], @[key, @"font"],
        @[key, @"contentTintColor"]];
    for (NSArray *pair in observed)
        [pair[0] addObserver:writes forKeyPath:pair[1] options:0 context:NULL];
    NSImage *original = image.image;
    for (int frame = 0; frame < 120; ++frame) {
        items[1].x += 0.25;
        [controls update:items count:count focused:0];
    }
    assert(!writes.count && original && image.image == original);
    items[5].label = "Unpin";
    items[5].symbol = "pin.slash";
    items[7].flags |= LilSelected;
    items[8].flags |= LilAccent;
    items[8].size = 22;
    [controls update:items count:count focused:0];
    assert(writes.count && [pin.title isEqual:@"Unpin"] && [pin.toolTip isEqual:@"Unpin"]);
    assert([pin.image.accessibilityDescription isEqual:@"Unpin"]);
    assert(image.enabled && image.image == original && [image.contentTintColor isEqual:NSColor.controlAccentColor]);
    assert(key.font.pointSize == 22 && [key.contentTintColor isEqual:NSColor.alternateSelectedControlTextColor]);
    for (NSArray *pair in observed) [pair[0] removeObserver:writes forKeyPath:pair[1]];
}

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
        NSView *canvas = [[NSView alloc] initWithFrame:bounds];
        [host addSubview:canvas];
        [w makeFirstResponder:host];
        LilControls *controls = [[LilControls alloc] initWithHost:host];
        __block uint32_t last = 0, calls = 0, edits = 0;
        __block BOOL accept = YES;
        __block NSString *text = nil;
        controls.activate = ^BOOL(uint32_t identifier) {
            if (!accept) return NO;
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
            {.id=5, .kind=LilContextItem, .group=42, .x=5, .y=140, .w=200, .h=32, .label="Pin",
                .flags=LilEnabled, .symbol="pin"},
            {.id=7, .kind=LilImage, .x=280, .y=10, .w=20, .h=20, .symbol="square"},
            {.id=8, .kind=LilFlexible, .x=310, .y=10, .w=40, .h=40, .flags=LilEnabled, .size=20, .label="1"},
        };
        const NSUInteger count = sizeof(items) / sizeof(items[0]);
        // Material can appear after the controls when transparency is restored.
        [controls update:items+1 count:count-1 focused:0];
        NSView *first = controls.children.firstObject;
        [controls update:items count:count focused:0];
        assert(host.subviews[0] == canvas && host.subviews[2] == first);
        assert(!calls && !edits && controls.children.count == 5);
        for (id child in NSAccessibilityUnignoredChildren(controls.children))
            assert([child accessibilityIdentifier] != nil);
        NSSwitch *toggle = (NSSwitch *)controls.children[0];
        NSSegmentedControl *segments = (NSSegmentedControl *)controls.children[1];
        NSSearchField *search = (NSSearchField *)controls.children[2];
        NSButton *pin = (NSButton *)controls.children[3];
        assert([toggle isKindOfClass:NSSwitch.class] && toggle.state == NSControlStateValueOff);
        assert([segments isKindOfClass:NSSegmentedControl.class] && segments.selectedSegment == 0);
        assert([search isKindOfClass:NSSearchField.class] && [pin isKindOfClass:NSButton.class] && pin.image);
        NSMenu *menu = [controls menuAtPoint:NSMakePoint(12, 150)];
        assert(menu.numberOfItems == 1 && ![controls menuAtPoint:NSMakePoint(12, 20)]);
        stableFrames(controls, items, count, (NSImageView *)[host viewWithTag:7]);
        // AppKit has already changed its state when a refused action arrives.
        accept = NO;
        toggle.state = NSControlStateValueOn;
        [toggle sendAction:toggle.action to:toggle.target];
        segments.selectedSegment = 1;
        [segments sendAction:segments.action to:segments.target];
        assert(!calls && toggle.state == NSControlStateValueOff && segments.selectedSegment == 0);
        accept = YES;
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
        assert(command(w, @"a", 0, NO) && NSEqualRanges(editor.selectedRange, NSMakeRange(0, 6)));
        assert(command(w, @"z", 6, NO) && edits == 2 && [text isEqual:@""]);
        assert(command(w, @"Z", 6, YES) && edits == 3 && [text isEqual:@"Résumé"]);
        items[4].value = "Résumé";
        editor.selectedRange = NSMakeRange(1, 3);
        [controls update:items count:count focused:4];
        assert(editor == search.currentEditor && NSEqualRanges(editor.selectedRange, NSMakeRange(1,3)));
        items[4].value = "Changed";
        [controls update:items count:count focused:4];
        assert([editor.string isEqual:@"Changed"] && edits == 3 && calls == 2);
        NSSearchFieldCell *cell = (NSSearchFieldCell *)search.cell;
        [editor setMarkedText:@"じ" selectedRange:NSMakeRange(1,0) replacementRange:NSMakeRange(0,0)];
        assert(controls.composing && editor.hasMarkedText);
        [cell setAccessibilityValue:@"Wrong"];
        toggle.state = NSControlStateValueOff;
        [toggle sendAction:toggle.action to:toggle.target];
        segments.selectedSegment = 1;
        [segments sendAction:segments.action to:segments.target];
        [menu performActionForItemAtIndex:0];
        assert(toggle.state == NSControlStateValueOn && segments.selectedSegment == 0 && calls == 2);
        items[4].w = 0;
        [controls update:items count:count focused:2];
        items[4].w = 260;
        items[4].kind = LilPush;
        [controls update:items count:count focused:2];
        assert(controls.composing && controls.focus == search && w.firstResponder == editor);
        assert([editor.string isEqual:@"じChanged"] && edits == 3);
        [editor insertText:@"字" replacementRange:editor.markedRange];
        assert(!controls.composing && edits == 4 && [text isEqual:@"字Changed"]);
        items[4].kind = LilSearch;
        items[4].value = "字Changed";
        [controls update:items count:count focused:0];
        assert(!search.currentEditor);
        [cell setAccessibilityValue:@"XYZ"];
        assert(edits == 5 && [text isEqual:@"XYZ"]);
        [cell setAccessibilitySelectedTextRange:NSMakeRange(1,1)];
        [cell setAccessibilitySelectedText:@"字"];
        assert(edits == 6 && [text isEqual:@"X字Z"]);
        items[4].value = "X字Z";
        [controls update:items count:count focused:0];
        [cell.cancelButtonCell performClick:search];
        assert(edits == 7 && [text isEqual:@""]);
        [controls update:items count:count focused:0];
        assert([search.stringValue isEqual:@"X字Z"] && edits == 7);
        // The menu remains actionable through animation, layout and focus changes.
        [menu performActionForItemAtIndex:0];
        assert(calls == 3 && last == 5);
        // A different row can offer an otherwise indistinguishable command.
        items[6].group++;
        [controls update:items count:count focused:0];
        [menu performActionForItemAtIndex:0];
        assert(calls == 3);
        menu = [controls menuAtPoint:NSMakePoint(12, 150)];
        [menu performActionForItemAtIndex:0];
        assert(calls == 4 && last == 5);
        items[6].flags = 0;
        [controls update:items count:count focused:0];
        items[6].flags = LilEnabled;
        [controls update:items count:count focused:0];
        [menu performActionForItemAtIndex:0];
        assert(calls == 4);
        menu = [controls menuAtPoint:NSMakePoint(12, 150)];
        id old = segments.cell.accessibilityChildren[1];
        items[3].id = 33;
        items[1].kind = LilPush;
        [controls update:items count:count focused:2];
        [old accessibilityPerformPress];
        assert(calls == 4 && !toggle.action && !segments.action);
        assert([controls.children[0] isKindOfClass:NSButton.class]);
        assert([controls moveSegment:1] && last == 33 && calls == 5);
        [controls update:NULL count:0 focused:0];
        assert(host.subviews.count == 1 && host.subviews.firstObject == canvas && !pin.action);
        [menu performActionForItemAtIndex:0];
        assert(calls == 5 && !NSApp.active && !NSApp.keyWindow);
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
