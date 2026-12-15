#import "../native/controls.h"
#import "../native/field.h"
#include <assert.h>

@interface Host : NSView @end
@implementation Host
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
@end

_Static_assert(sizeof(LilControlSpec) == 80, "Control must match Rust");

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

static void viewportClipping(Host *host) {
    LilControls *controls = [[LilControls alloc] initWithHost:host];
    LilControlSpec items[] = {
        {.id=1, .kind=LilGlass, .x=10, .y=40, .w=300, .h=48},
        {.id=2, .kind=LilSegment, .x=25, .y=48, .w=80, .h=32, .group=2, .flags=LilSelected|LilEnabled, .label="A"},
        {.id=3, .kind=LilSegment, .x=105, .y=48, .w=80, .h=32, .group=2, .flags=LilEnabled, .label="B"},
        {.id=4, .kind=LilSymbol, .x=200, .y=48, .w=40, .h=32, .flags=LilEnabled, .symbol="star", .label="Star"},
        {.id=5, .kind=LilSearch, .x=12, .y=120, .w=220, .h=30, .flags=LilEnabled, .label="Find", .value="hello"},
    };
    const size_t count = sizeof(items) / sizeof(items[0]);
    [controls update:items count:count focused:5];
    NSView *glass = host.subviews[1].subviews.firstObject;
    NSView *effect = glass.subviews.firstObject;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) assert([effect isKindOfClass:NSGlassEffectView.class]);
#endif
    assert(effect && NSEqualSizes(effect.frame.size, NSMakeSize(300, 48)));
    NSSegmentedControl *segments = (NSSegmentedControl *)controls.children[0];
    NSControl *star = controls.children[1];
    NSSearchField *field = (NSSearchField *)controls.children[2];
    NSTextView *editor = (NSTextView *)field.currentEditor;
    assert(editor);
    editor.selectedRange = NSMakeRange(1, 3);
    NSRect original = segments.frame;
    for (int step=0; step<=48; ++step) {
        // Move the viewport edge one point in from the material, then
        // halfway through the group, then all the way back.
        CGFloat edge = 40 + MIN(step, 48-step);
        for (size_t i=0; i<count; ++i) {
            items[i].flags |= LilHasClip;
            items[i].clip[0] = 5;
            items[i].clip[1] = edge;
            items[i].clip[2] = 350;
            items[i].clip[3] = 135-edge;
        }
        [controls update:items count:count focused:5];
        assert(glass.superview.superview == host && glass.subviews.firstObject == effect);
        assert(NSEqualRects(glass.frame, NSMakeRect(10,40,300,48)));
        NSRect visibleGlass = NSIntersectionRect(glass.bounds, glass.visibleRect);
        assert(NSHeight(visibleGlass) == 88-edge && NSHeight(effect.frame) == 48);
        assert(controls.children[0] == segments && NSEqualRects(segments.frame, original));
        assert(segments.selectedSegment == 0 && [segments tagForSegment:1] == 3);
        assert(controls.children[1] == star && controls.children[2] == field);
        assert(field.currentEditor == editor && NSEqualRanges(editor.selectedRange, NSMakeRange(1,3)));
        if (edge == 64) {
            NSPoint hidden = NSMakePoint(220, 58), visible = NSMakePoint(220, 70);
            assert(![star.superview hitTest:hidden] && [star.superview hitTest:visible] == star);
            assert(![star.superview hitTest:NSMakePoint(300, 70)]);
            assert(![glass.superview hitTest:visible]);
            assert(!LilVisibleAtScreenPoint(star, [host.window convertPointToScreen:
                [host convertPoint:hidden toView:nil]]));
            assert(LilVisibleAtScreenPoint(star, [host.window convertPointToScreen:
                [host convertPoint:visible toView:nil]]));
        }
    }
    [controls close];
    assert(host.subviews.count == 1 && !star.window && !effect.window);
}

static void disabledControls(Host *host) {
    LilControls *controls = [[LilControls alloc] initWithHost:host];
    __block uint32_t calls = 0, last = 0;
    controls.activate = ^BOOL(uint32_t identifier) {
        ++calls;
        last = identifier;
        return YES;
    };
    LilControlSpec items[] = {
        {.id=1, .kind=LilSwitch, .label="Sync", .x=10, .y=10, .w=60, .h=32, .flags=LilSelected},
        {.id=2, .kind=LilSegment, .group=2, .label="A", .x=90, .y=10, .w=60, .h=32},
        {.id=3, .kind=LilSegment, .group=2, .label="B", .x=150, .y=10, .w=60, .h=32},
        {.id=4, .kind=LilSegment, .group=2, .label="C", .x=210, .y=10, .w=60, .h=32, .flags=LilSelected},
        {.id=5, .kind=LilSegment, .group=2, .label="D", .x=270, .y=10, .w=60, .h=32},
    };
    const NSUInteger count = sizeof(items) / sizeof(items[0]);
    [controls update:items count:count focused:1];
    NSSwitch *toggle = (NSSwitch *)controls.children[0];
    NSSegmentedControl *group = (NSSegmentedControl *)controls.children[1];
    assert(!toggle.enabled && !toggle.isAccessibilityEnabled && toggle.state == NSControlStateValueOn);
    assert(!group.enabled && !group.isAccessibilityEnabled && group.selectedSegment == 2);
    assert(!controls.focus && ![controls moveSegment:1]);
    [toggle accessibilityPerformPress];
    [group.cell.accessibilityChildren[1] accessibilityPerformPress];
    assert(!calls && toggle.state == NSControlStateValueOn && group.selectedSegment == 2);
    toggle.state = NSControlStateValueOff;
    [toggle sendAction:toggle.action to:toggle.target];
    group.selectedSegment = 1;
    [group sendAction:group.action to:group.target];
    assert(!calls && toggle.state == NSControlStateValueOn && group.selectedSegment == 2);

    // The first segment is the group's stable ID. Its own enabled state
    // doesn't determine whether the rest of the group can receive focus.
    items[2].flags = LilEnabled;
    items[4].flags = LilEnabled;
    [controls update:items count:count focused:3];
    assert(controls.focus == group && host.window.firstResponder == group && group.enabled);
    assert(![group isEnabledForSegment:0] && [group isEnabledForSegment:1]);
    assert(![group isEnabledForSegment:2] && [group isEnabledForSegment:3]);
    assert(![group.cell.accessibilityChildren[2] isAccessibilityEnabled]);
    assert([group.cell.accessibilityChildren[3] isAccessibilityEnabled]);
    // Focusing B preserves the disabled selection C. Arrows start at B.
    assert(group.selectedSegment == 2 && [controls moveSegment:-1] && !calls);
    assert([controls moveSegment:1] && group.selectedSegment == 3 && calls == 1 && last == 5);
    assert([controls moveSegment:1] && calls == 1);
    assert([controls moveSegment:-1] && group.selectedSegment == 1 && calls == 2 && last == 3);
    items[2].flags |= LilSelected;
    items[3].flags = 0;
    [controls update:items count:count focused:3];
    [group.cell.accessibilityChildren[0] accessibilityPerformPress];
    group.selectedSegment = 2;
    [group sendAction:group.action to:group.target];
    assert(calls == 2 && group.selectedSegment == 1);
    assert([controls moveSegment:1] && group.selectedSegment == 3 && calls == 3 && last == 5);
    items[2].flags = LilEnabled;
    [controls update:items count:count focused:3];
    assert(group.selectedSegment == -1 && [controls moveSegment:1] && calls == 4 && last == 5);

    // A stale focus ID cannot keep a now-disabled control active.
    items[2].flags = items[4].flags = 0;
    [controls update:items count:count focused:3];
    assert(!group.enabled && !controls.focus && host.window.firstResponder == host);
    assert(![controls moveSegment:1] && calls == 4);
    items[0].flags = LilEnabled;
    [controls update:items count:count focused:1];
    assert(controls.focus == toggle && toggle.enabled && toggle.state == NSControlStateValueOff);
    items[0].flags = 0;
    [controls update:items count:count focused:1];
    assert(!controls.focus && !toggle.enabled && toggle.state == NSControlStateValueOff && calls == 4);
    [controls close];
}

// Exercise AppKit's actual menu objects and action dispatch without showing
// a menu, activating the app or sending events to the desktop.
static void contextMenus(Host *host) {
    LilControls *controls = [[LilControls alloc] initWithHost:host];
    __block uint32_t calls = 0, last = 0;
    controls.activate = ^BOOL(uint32_t identifier) {
        ++calls;
        last = identifier;
        return YES;
    };
    LilControlSpec items[] = {
        {.kind=LilMenuHeader, .label="Document"},
        {.kind=LilMenuAction, .id=1, .label="Open", .flags=LilEnabled, .symbol="folder"},
        {.kind=LilMenuSeparator},
        {.kind=LilMenuSubmenu, .label="View", .flags=LilEnabled, .symbol="eye"},
        {.kind=LilMenuCheck, .depth=1, .id=2, .label="Grid", .flags=LilEnabled | LilSelected},
        {.kind=LilMenuCheck, .depth=1, .id=3, .label="Rulers", .flags=LilEnabled},
        {.kind=LilMenuMixed, .depth=1, .id=4, .label="Guides", .flags=LilEnabled},
        {.kind=LilMenuSubmenu, .depth=1, .label="Sort", .flags=LilEnabled},
        {.kind=LilMenuRadio, .depth=2, .id=5, .label="Name", .flags=LilEnabled | LilSelected},
        {.kind=LilMenuRadio, .depth=2, .id=6, .label="Date", .flags=LilEnabled},
        {.kind=LilMenuSubmenu, .label="Export"},
        {.kind=LilMenuAction, .depth=1, .id=7, .label="PDF", .flags=LilEnabled},
        {.kind=LilMenuAction, .id=8, .label="Share"},
        {.kind=LilMenuAction, .id=9, .label="Delete", .flags=LilEnabled | LilDestructive},
        {.kind=LilContextItem, .id=10, .label="Other", .flags=LilEnabled},
    };
    const NSUInteger count = sizeof(items) / sizeof(items[0]);
    for (NSUInteger i = 0; i < count; ++i) {
        items[i].group = 42;
        items[i].x = 20;
        items[i].y = 80;
        items[i].w = 100;
        items[i].h = 30;
    }
    items[count - 1].x = 80;
    items[count - 1].group = 43;
    [controls update:items count:count focused:1];
    assert(!controls.children.count && !controls.focus);
    assert(![controls menuAtPoint:NSMakePoint(30, 110)] && ![controls menuAtPoint:NSMakePoint(180, 85)]);
    NSMenu *overlap = [controls menuAtPoint:NSMakePoint(95, 85)];
    assert(overlap.numberOfItems == 8 && overlap.itemArray.lastObject.tag == 10);
    [overlap cancelTracking];
    NSMenu *other = [controls menuAtPoint:NSMakePoint(120, 85)];
    [overlap performActionForItemAtIndex:7];
    assert(!calls && other.numberOfItems == 1 && [other itemWithTag:10]);
    [other performActionForItemAtIndex:0];
    assert(calls == 1 && last == 10);

    NSPoint point = NSMakePoint(20, 80);
    NSMenu *menu = [controls menuAtPoint:point];
    NSMenu *view = [menu itemWithTitle:@"View"].submenu;
    NSMenu *sort = [view itemWithTitle:@"Sort"].submenu;
    assert(menu.numberOfItems == 7 && view.numberOfItems == 4 && sort.numberOfItems == 2);
    assert(!menu.autoenablesItems && !view.autoenablesItems && !sort.autoenablesItems);
    assert([menu itemAtIndex:0].isSectionHeader && ![menu itemAtIndex:0].action);
    assert([menu itemAtIndex:2].isSeparatorItem && ![menu itemAtIndex:2].action);
    assert([menu itemWithTag:1].image && [menu itemWithTitle:@"View"].image);
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 270000
    if (@available(macOS 27.0, *))
        assert([menu itemWithTag:1].preferredImageVisibility == NSMenuItemImageVisibilityVisible);
#endif
    assert([view itemWithTag:2].state == NSControlStateValueOn);
    assert([view itemWithTag:3].state == NSControlStateValueOff);
    assert([view itemWithTag:4].state == NSControlStateValueMixed);
    assert([sort itemWithTag:5].state == NSControlStateValueOn);
    assert([sort itemWithTag:6].state == NSControlStateValueOff);
    NSImage *dot = [sort itemWithTag:5].onStateImage;
    assert(dot && dot != [view itemWithTag:2].onStateImage);
    NSAttributedString *title = [menu itemWithTag:9].attributedTitle;
    assert([[title attribute:NSForegroundColorAttributeName atIndex:0 effectiveRange:NULL]
        isEqual:NSColor.systemRedColor]);
    NSMenuItem *export = [menu itemWithTitle:@"Export"];
    NSMenuItem *pdf = [export.submenu itemWithTag:7];
    assert(![menu itemWithTag:8].enabled && !export.enabled && pdf && !pdf.enabled);
    [NSApp sendAction:pdf.action to:pdf.target from:pdf];
    assert(calls == 1);
    [controls update:items count:count focused:0];
    [sort performActionForItemAtIndex:1];
    assert(calls == 2 && last == 6);

    // Replacing any ancestor must retire an otherwise identical leaf.
    items[3].label = "Preview";
    [controls update:items count:count focused:0];
    [sort performActionForItemAtIndex:1];
    assert(calls == 2);
    menu = [controls menuAtPoint:point];
    sort = [[menu itemWithTitle:@"Preview"].submenu itemWithTitle:@"Sort"].submenu;
    items[7].flags = 0;
    [controls update:items count:count focused:0];
    items[7].flags = LilEnabled;
    [controls update:items count:count focused:0];
    [sort performActionForItemAtIndex:1];
    assert(calls == 2);
    menu = [controls menuAtPoint:point];
    view = [menu itemWithTitle:@"Preview"].submenu;
    items[4].flags = LilEnabled;
    items[13].flags = LilEnabled;
    [controls update:items count:count focused:0];
    [view performActionForItemAtIndex:0];
    [menu performActionForItemAtIndex:[menu indexOfItemWithTag:9]];
    assert(calls == 2);
    // A changed owner or invalid depth must never promote a child into a
    // different branch or into the top-level menu.
    items[9].depth = UINT32_MAX;
    items[11].group++;
    [controls update:items count:count focused:0];
    menu = [controls menuAtPoint:point];
    view = [menu itemWithTitle:@"Preview"].submenu;
    assert([view itemWithTitle:@"Sort"].submenu.numberOfItems == 1 && ![menu itemWithTag:9].attributedTitle);
    assert(![menu itemWithTitle:@"Export"].submenu.numberOfItems && menu.numberOfItems == 7);
    assert([view itemWithTag:2].state == NSControlStateValueOff);
    for (NSUInteger i = 0; i < count; ++i) items[i].w = 30;
    [controls update:items count:count focused:0];
    [view performActionForItemAtIndex:0];
    assert(calls == 2 && ![controls menuAtPoint:NSMakePoint(51, 85)]);
    menu = [controls menuAtPoint:point];
    [controls close];
    [menu performActionForItemAtIndex:1];
    assert(calls == 2 && !NSApp.active && !NSApp.keyWindow);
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
        assert(host.subviews[0] == canvas && host.subviews[2] == first.superview);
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
        assert(NSIsEmptyRect(search.superview.frame));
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
        viewportClipping(host);
        disabledControls(host);
        contextMenus(host);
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
            memset(pixels, 0, side * side * 4);
            LilControlSpec clipped = button;
            clipped.flags |= LilHasClip;
            clipped.clip[0] = 6;
            clipped.clip[1] = 21;
            clipped.clip[2] = 75;
            clipped.clip[3] = 100;
            assert(lil_preview_controls(&clipped, 1, pixels, side, side, scale, scale == 2, NULL, NULL));
            ink = false;
            for (unsigned y=0; y<side; ++y)
                for (unsigned x=0; x<side; ++x)
                    if (pixels[(y*side+x)*4+3]) {
                        assert(y >= 21*scale && x < 81*scale);
                        ink = true;
                    }
            assert(ink);
            free(pixels);
        }
    }
}
