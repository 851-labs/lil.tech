// Inject events directly into this process's hidden view. No global event taps.
#import "../native/window.m"
#include <assert.h>

_Static_assert(sizeof(LilWindowOptions) == 32, "Window options must match Rust");
_Static_assert(sizeof(LilEvent) == 72, "Event must match Rust");
_Static_assert(LilActivateControl == 16 && LilActivateOption == 14 && sizeof(LilAXItem) == 24,
               "Accessibility events must match Rust");

@implementation LilView (IdleCheck)
- (BOOL)waitingForInput { return !_pending && _link.paused; }
@end

static int frames, resizes, wakeups;
static LilEvent last;
static NSString *query;

static uint32_t input(void *context, const LilEvent *event) {
    assert(NSThread.isMainThread && !NSApp.active && !NSApp.keyWindow);
    assert(event->time >= last.time);
    last = *event;
    if (event->kind == LilEdit)
        query = [[NSString alloc] initWithBytes:event->text length:event->text_len encoding:NSUTF8StringEncoding];
    if (event->kind == LilResize) resizes++;
    if (event->kind == LilCommandsReady) {
        wakeups++;
        return LilCloseWindow;
    }
    return LilHandled;
}

static void key(unsigned short code, NSString *value, NSEventModifierFlags flags,
                uint32_t expected, unsigned modifiers) {
    NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:flags timestamp:0 windowNumber:activeView.window.windowNumber context:nil
        characters:value charactersIgnoringModifiers:value isARepeat:YES keyCode:code];
    [activeView send:LilKeyDown event:event];
    assert(last.repeat && last.key == expected && last.modifiers == modifiers);
}

static void pointer(NSEventType type, float x, float y) {
    NSWindow *window = activeView.window;
    NSPoint p = NSMakePoint(x, activeView.bounds.size.height - y);
    NSEvent *event = [NSEvent mouseEventWithType:type location:p modifierFlags:NSEventModifierFlagShift
        timestamp:0 windowNumber:window.windowNumber context:nil eventNumber:0 clickCount:1 pressure:0.5];
    if (type == NSEventTypeLeftMouseDown) [activeView mouseDown:event];
    else if (type == NSEventTypeLeftMouseDragged) [activeView mouseDragged:event];
    else [activeView mouseUp:event];
    assert(last.x == x && last.y == y && last.modifiers == LilShift);
}

// The same ID can name a tab, pane, message and command. Press each in turn.
static void accessibility(void) {
    const LilAXItem items[] = {
        {LilAXTab, 1, 15, 10, 100, 24}, {LilAXPane, 1, 10, 44, 300, 180},
        {LilAXRow, 1, 12, 46, 80, 25}, {LilAXButton, 256, 12, 78, 80, 25},
        {LilAXText, 1, 100, 46, 150, 120},
    };
    const char *labels[] = {NULL, NULL, "Ada", "Reload", "Some mail"};
    lil_window_accessibility(items, 5, 1, 1, labels, 1);
    NSArray *children = activeView.accessibilityChildren;
    assert(children.count == 5);
    assert([children[0] accessibilityPerformPress] && last.kind == LilActivateTab && last.key == 1);
    assert([children[1] accessibilityPerformPress] && last.kind == LilFocusPane && last.key == 1);
    assert([children[2] accessibilityPerformPress] && last.kind == LilActivateControl && last.key == 1);
    assert([children[3] accessibilityPerformPress] && last.kind == LilActivateControl && last.key == 256);
    assert(![children[4] accessibilityPerformPress] && last.key == 256);
    const LilAXItem menu[] = {{LilAXOption, 1, 20, 80, 240, 28}};
    const char *commands[] = {"split pane right"};
    lil_window_options(menu, 1, commands, 1);
    for (NSAccessibilityElement *child in children) assert(![child accessibilityPerformPress]);
    NSAccessibilityElement *option = activeView.accessibilityChildren.firstObject;
    assert([option accessibilityPerformPress] && last.kind == LilActivateOption && last.key == 1);
    lil_window_accessibility(items, 5, 1, 1, labels, 1);
    assert(![option accessibilityPerformPress]);
    assert([activeView.accessibilityChildren[2] accessibilityPerformPress] && last.kind == LilActivateControl);
    assert(![children[2] accessibilityPerformPress]);
}

static void multiline(void) {
    const uint8_t initial[] = "one\n🌊\0two";
    const uint8_t model[] = "updated";
    assert(lil_window_editor(12, 90, 80, 300, 180, initial, sizeof(initial) - 1, 1));
    NSTextView *body = (NSTextView *)activeView.window.firstResponder;
    assert([body isKindOfClass:NSTextView.class] && body.string.length == 10);
    assert(activeView.accessibilityFocusedUIElement == body);
    [body insertText:@"!" replacementRange:NSMakeRange(body.string.length, 0)];
    assert(last.kind == LilEdit && last.key == LilFieldChanged && last.field_id == 12);
    assert(last.text_len == sizeof(initial) && [query isEqual:body.string]);

    body.selectedRange = NSMakeRange(4, 2);
    assert(lil_window_editor(12, 90, 80, 420, 200, model, sizeof(model) - 1, 1));
    assert(activeView.window.firstResponder == body && [body.string isEqual:query]);
    assert(NSEqualRanges(body.selectedRange, NSMakeRange(4, 2)));
    [body setMarkedText:@"じ" selectedRange:NSMakeRange(1, 0) replacementRange:body.selectedRange];
    assert(lil_window_editor_is_composing());
    assert(!lil_window_editor(12, 90, 80, 420, 200, model, sizeof(model) - 1, 2));
    assert(!lil_window_editor(13, 90, 80, 420, 200, model, sizeof(model) - 1, 1));
    assert(!lil_window_editor(0, 0, 0, 0, 0, NULL, 0, 0));
    assert(body.hasMarkedText);
    [body insertText:@"字" replacementRange:body.markedRange];
    assert(!lil_window_editor_is_composing() && [body.string isEqual:query]);

    NSString *committed = query;
    assert(lil_window_editor(12, 90, 80, 420, 200, model, sizeof(model) - 1, 2));
    assert([body.string isEqual:@"updated"] && query == committed && body.undoManager.canUndo);
    assert(lil_window_editor(13, 90, 80, 420, 200, initial, sizeof(initial) - 1, 1));
    NSTextView *next = (NSTextView *)activeView.window.firstResponder;
    assert(next != body && !next.undoManager.canUndo && next.string.length == 10);
    assert(lil_window_editor(0, 0, 0, 0, 0, NULL, 0, 0));
    assert(activeView.window.firstResponder == activeView);
}

static void events(void) {
    accessibility();
    NSEventModifierFlags cmd = NSEventModifierFlagCommand, shift = NSEventModifierFlagShift;
    NSEventModifierFlags alt = NSEventModifierFlagOption, ctrl = NSEventModifierFlagControl;
    key(2, @"D", cmd | shift | alt, 'd', LilCommand | LilShift | LilOption);
    key(13, @"w", cmd, 'w', LilCommand);
    key(30, @"}", cmd | shift, ']', LilCommand | LilShift);
    key(33, @"{", cmd | shift, '[', LilCommand | LilShift);
    key(48, @"\x19", ctrl | shift, 9, LilControl | LilShift);
    key(36, @"\r", cmd | shift, 13, LilCommand | LilShift);
    key(123, @"\uf702", cmd | shift | ctrl, NSLeftArrowFunctionKey, LilCommand | LilShift | LilControl);
    key(124, @"\uf703", cmd | shift | alt, NSRightArrowFunctionKey, LilCommand | LilShift | LilOption);
    key(125, @"\uf701", cmd | alt, NSDownArrowFunctionKey, LilCommand | LilOption);
    key(126, @"\uf700", cmd | ctrl, NSUpArrowFunctionKey, LilCommand | LilControl);

    pointer(NSEventTypeLeftMouseDown, 140, 12);
    assert(last.kind == LilMouseDown);
    pointer(NSEventTypeLeftMouseDragged, -200, 701);
    assert(last.kind == LilMouseDragged);
    pointer(NSEventTypeLeftMouseUp, -200, 701);
    assert(last.kind == LilMouseUp);
    [activeView windowDidResignKey:[NSNotification notificationWithName:NSWindowDidResignKeyNotification object:activeView.window]];
    assert(last.kind == LilCancel);
    BOOL current = NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    [activeView setReduceMotion:!current];
    assert(last.kind == LilMotionPreference && last.reduce_motion != current);
    [activeView motionChanged:nil];
    assert(last.kind == LilMotionPreference && last.reduce_motion == current);

    lil_window_field(1, 50, 40, 200, 22, "split", "Search");
    NSTextView *editor = (NSTextView *)activeView.window.firstResponder;
    assert([editor isKindOfClass:NSTextView.class]);
    [editor insertText:@" down" replacementRange:NSMakeRange(NSNotFound, 0)];
    assert(last.kind == LilEdit && last.field_id == 1 && last.key == LilFieldChanged && [query isEqual:@"split down"]);
    lil_window_field(1, 50, 40, 260, 22, "stale", "Search");
    assert(editor == activeView.window.firstResponder && [editor.string isEqual:query]);
    lil_window_field(5, 40, 245, 440, 22, "See you", "Reply");
    editor = (NSTextView *)activeView.window.firstResponder;
    [editor insertText:@" at noon" replacementRange:NSMakeRange(NSNotFound, 0)];
    assert(last.field_id == 5 && [query isEqual:@"See you at noon"]);
    editor.selectedRange = NSMakeRange(4, 3);
    lil_window_field(5, 40, 215, 300, 22, "See you", "Reply");
    assert(editor == activeView.window.firstResponder && [editor.string isEqual:query]);
    assert(NSEqualRanges(editor.selectedRange, NSMakeRange(4, 3)));
    [editor.undoManager undo];
    assert([editor.string isEqual:@"See you"]);
    lil_window_field(0, 0, 0, 0, 0, NULL, NULL);
    assert(activeView.window.firstResponder == activeView);
    multiline();
    [activeView.window setContentSize:NSMakeSize(1050, 700)];
}

static bool frame(void *context, double now, float width, float height, float scale, void *p) {
    id<CAMetalDrawable> drawable = (__bridge id<CAMetalDrawable>)p;
    assert(!NSApp.active && !NSApp.keyWindow && activeView.window.alphaValue == 0);
    assert(drawable.texture.width == width * scale && drawable.texture.height == height * scale);
    [drawable present];
    frames++;
    if (frames == 1) {
        assert(width == 820 && height == 560);
        NSWindow *window = activeView.window;
        assert(window.ignoresMouseEvents && !window.keyWindow);
        assert(window.styleMask & NSWindowStyleMaskResizable);
        assert(NSEqualSizes(window.contentMinSize, NSMakeSize(380, 260)));
        assert([window.title isEqual:@"手紙 ✉️"]);
        NSMenu *menu = applicationMenu(window).itemArray.firstObject.submenu;
        assert([menu.title isEqual:window.title]);
        NSMenuItem *quit = menu.itemArray.firstObject;
        assert([quit.title isEqual:@"Quit 手紙 ✉️"] && [quit.keyEquivalent isEqual:@"q"]);
        assert(quit.action == @selector(performClose:) && quit.target == window);
        dispatch_async(dispatch_get_main_queue(), ^{ events(); });
    } else {
        assert(width == 1050 && height == 700);
        dispatch_async(dispatch_get_main_queue(), ^{
            assert([activeView waitingForInput]);
            NSWindow *window = activeView.window;
            [activeView windowDidChangeOcclusionState:
                [NSNotification notificationWithName:NSWindowDidChangeOcclusionStateNotification object:window]];
            assert([activeView waitingForInput]);
            [activeView windowDidResize:
                [NSNotification notificationWithName:NSWindowDidResizeNotification object:window]];
            assert([activeView waitingForInput]);
            [activeView windowDidChangeBackingProperties:
                [NSNotification notificationWithName:NSWindowDidChangeBackingPropertiesNotification object:window]];
            assert([activeView waitingForInput]);
            [activeView motionChanged:nil];
            assert([activeView waitingForInput]);
            dispatch_async(dispatch_get_global_queue(QOS_CLASS_DEFAULT, 0), ^{ lil_window_wake(); });
        });
    }
    return false;
}

int main(void) {
    @autoreleasepool {
        LilWindowOptions options = {
            .title = "手紙 ✉️", .width = 820, .height = 560,
            .min_width = 380, .min_height = 260, .smoke_ms = 1800,
        };
        LilWindowOptions invalid = options;
        invalid.title = "\xff";
        assert(lil_window_run(NULL, NULL, invalid, input, frame) == 1);
        assert(!activeView && !frames && !resizes);
        int status = lil_window_run(NULL, NULL, options, input, frame);
        assert(!NSApp.active && !NSApp.keyWindow && !activeView && !status);
        assert(frames == 2 && resizes >= 2 && wakeups == 1);
        lil_window_wake();
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.05]];
        assert(wakeups == 1);
    }
}
