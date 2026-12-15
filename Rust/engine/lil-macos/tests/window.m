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

// Give nil-target actions a real responder chain without making the smoke
// window key, activating this application or installing a desktop menu.
@interface MenuTestApp : NSApplication
@property (nonatomic, weak) NSWindow *menuWindow;
@end
@implementation MenuTestApp
- (NSWindow *)mainWindow { return self.menuWindow ?: super.mainWindow; }
@end

static int frames, resizes, wakeups, editorRequests, edits;
static LilEvent last;
static BOOL expectDark;
static NSString *query;

static void form(BOOL second, const char *value) {
    LilControlSpec toggle = {.id=70, .kind=LilSwitch, .label="Option",
        .x=50, .y=second ? 110 : 140, .w=60, .h=32, .flags=LilEnabled|LilHasClip,
        .clip={0, second ? 120 : 130, 180, 80}};
    if (second) toggle.flags |= LilSelected;
    lil_window_controls(&toggle, 1, 0);
    lil_window_field(second ? 61 : 60, 50, 40, 240, 22, value, "Entry", NULL);
}

static uint32_t input(void *context, const LilEvent *event) {
    assert(NSThread.isMainThread && !NSApp.active && !NSApp.keyWindow);
    assert(event->time > 0 && event->time <= CACurrentMediaTime());
    last = *event;
    if (frames == 3 && event->kind == LilKeyDown && event->key == NSTabCharacter) {
        form(YES, "a");
        return LilHandled | LilRedraw;
    }
    if (event->kind == LilEdit) {
        if (event->key == LilFieldChanged) ++edits;
        query = [[NSString alloc] initWithBytes:event->text length:event->text_len encoding:NSUTF8StringEncoding];
    }
    if (event->kind == LilActivateControl && (event->key == 12 || event->key == 13)) {
        // The managed host applies focus synchronously from its input callback.
        editorRequests++;
        assert(lil_window_focus_editor(true));
    }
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

static void pointer(NSEventType type, float x, float y, double timestamp) {
    NSWindow *window = activeView.window;
    NSPoint p = NSMakePoint(x, activeView.bounds.size.height - y);
    NSEvent *event = [NSEvent mouseEventWithType:type location:p modifierFlags:NSEventModifierFlagShift
        timestamp:timestamp windowNumber:window.windowNumber context:nil eventNumber:0 clickCount:1 pressure:0.5];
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

static NSEvent *keyEvent(unsigned short code, NSString *key, NSEventModifierFlags flags) {
    return [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:flags timestamp:0 windowNumber:activeView.window.windowNumber context:nil
        characters:key charactersIgnoringModifiers:key isARepeat:NO keyCode:code];
}

static NSMenuItem *editItem(NSMenu *edit, SEL action, NSString *key) {
    NSInteger index = [edit indexOfItemWithTarget:nil andAction:action];
    assert(index >= 0);
    NSMenuItem *item = [edit itemAtIndex:index];
    assert(!item.target && [item.keyEquivalent isEqual:key]);
    assert(item.keyEquivalentModifierMask == NSEventModifierFlagCommand);
    return item;
}

static void menuActions(NSMenu *edit, uint32_t field) {
    NSWindow *window = activeView.window;
    NSTextView *editor = (NSTextView *)window.firstResponder;
    assert([editor isKindOfClass:NSTextView.class] && [editor.string isEqual:@"One"]);
    NSMenuItem *undo = editItem(edit, @selector(undo:), @"z");
    NSMenuItem *redo = editItem(edit, @selector(redo:), @"Z");
    NSMenuItem *cut = editItem(edit, @selector(cut:), @"x");
    NSMenuItem *copy = editItem(edit, @selector(copy:), @"c");
    NSMenuItem *paste = editItem(edit, @selector(paste:), @"v");
    NSMenuItem *select = editItem(edit, @selector(selectAll:), @"a");
    editor.selectedRange = NSMakeRange(3, 0);
    [edit update];
    assert(!cut.enabled && !copy.enabled && !undo.enabled && !redo.enabled && select.enabled);
    // Validate clipboard commands without performing any of them.
    for (NSMenuItem *item in @[cut, copy, paste])
        assert([NSApp targetForAction:item.action to:nil from:item] == editor);
    [edit performActionForItemAtIndex:[edit indexOfItem:select]];
    assert(NSEqualRanges(editor.selectedRange, NSMakeRange(0, 3)));
    [edit update];
    assert(cut.enabled && copy.enabled);

    int before = edits;
    [editor insertText:@"Two" replacementRange:editor.selectedRange];
    assert(edits == before + 1 && last.field_id == field && [query isEqual:@"Two"]);
    [edit update];
    assert(undo.enabled && !redo.enabled);
    [edit performActionForItemAtIndex:[edit indexOfItem:undo]];
    assert(edits == before + 2 && last.field_id == field && [query isEqual:@"One"]);
    [edit update];
    assert(!undo.enabled && redo.enabled);
    NSEventModifierFlags cmd = NSEventModifierFlagCommand;
    assert([edit performKeyEquivalent:keyEvent(6, @"Z", cmd | NSEventModifierFlagShift)]);
    assert(edits == before + 3 && last.field_id == field && [query isEqual:@"Two"]);
    // The existing keyboard route and the undo notification must agree.
    assert([window performKeyEquivalent:keyEvent(6, @"z", cmd)]);
    assert(edits == before + 4 && last.field_id == field && [query isEqual:@"One"]);
    assert(window.firstResponder == editor && [editor.string isEqual:query]);

    [editor setMarkedText:@"に" selectedRange:NSMakeRange(1, 0) replacementRange:NSMakeRange(0, 3)];
    [edit update];
    assert(editor.hasMarkedText && !undo.enabled && !redo.enabled && !select.enabled);
    [edit performKeyEquivalent:keyEvent(6, @"z", cmd)];
    assert(editor.hasMarkedText && [editor.string isEqual:@"に"] && edits == before + 4);
    [editor insertText:@"日本" replacementRange:editor.markedRange];
    [edit update];
    assert(!editor.hasMarkedText && undo.enabled && select.enabled);
    assert(edits == before + 5 && last.field_id == field && [query isEqual:@"日本"]);
}

static void clipboardWrites(void) {
    NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
    assert(board);
    const uint8_t code[] = "fn main() {\n    // 日本 🚲\0end\n}\n";
    assert(writeClipboard(board, code, sizeof(code) - 1));
    NSString *copied = [board stringForType:NSPasteboardTypeString];
    assert([copied isEqual:@"fn main() {\n    // 日本 🚲\0end\n}\n"]);
    NSInteger change = board.changeCount;
    const uint8_t invalid[] = {0xff};
    assert(!writeClipboard(board, invalid, sizeof(invalid)) && board.changeCount == change);
    assert(writeClipboard(board, (const uint8_t *)"", 0));
    assert([[board stringForType:NSPasteboardTypeString] isEqual:@""]);
    [board releaseGlobally];
}

static void editMenu(void) {
    NSWindow *window = activeView.window;
    MenuTestApp *app = (MenuTestApp *)NSApp;
    app.menuWindow = window;
    NSMenu *bar = applicationMenu(window, activeView.systemEditor);
    NSMenu *edit = [bar itemWithTitle:@"Edit"].submenu;
    assert(edit.autoenablesItems && !app.active && !app.keyWindow);
    assert(lil_window_editor(40, 50, 80, 300, 180, (const uint8_t *)"One", 3, 0, NULL));
    assert(lil_window_focus_editor(true));
    menuActions(edit, 40);
    assert(lil_window_focus_editor(false));
    LilControlSpec search = {.id=41, .kind=LilSearch, .x=50, .y=40, .w=200, .h=30,
                             .label="Search", .flags=LilEnabled, .value="One"};
    lil_window_controls(&search, 1, 41);
    menuActions(edit, 41);
    lil_window_controls(NULL, 0, 0);
    assert(lil_window_editor(0, 0, 0, 0, 0, NULL, 0, 0, NULL));
    [edit update];
    assert(!editItem(edit, @selector(copy:), @"c").enabled);
    assert(!app.active && !app.keyWindow);
    app.menuWindow = nil;
}

static NSPoint screenPoint(CGFloat x, CGFloat y) {
    NSPoint p = [activeView convertPoint:NSMakePoint(x, y) toView:nil];
    return [activeView.window convertPointToScreen:p];
}

static NSRect visibleFrame(NSView *view) {
    return [view convertRect:NSIntersectionRect(view.bounds, view.visibleRect) toView:activeView];
}

static void navigation(NSTextView *field) {
    assert(activeView.managedFocus);
    NSEvent *tab = keyEvent(48, @"\t", 0);
    NSEvent *backtab = keyEvent(48, @"\x19", NSEventModifierFlagShift);
    assert(![activeView handleKey:tab] && ![activeView handleKey:backtab]);
    [field interpretKeyEvents:@[tab]];
    assert(last.kind == LilKeyDown && last.key == 9 && !last.modifiers && !last.repeat);
    [field interpretKeyEvents:@[backtab]];
    assert(last.kind == LilKeyDown && last.key == 9 && last.modifiers == LilShift);
    assert(field == activeView.window.firstResponder);
    NSEventModifierFlags cmd = NSEventModifierFlagCommand;
    assert(![activeView handleKey:keyEvent(0, @"a", cmd)]);
    assert(![activeView handleKey:keyEvent(6, @"Z", cmd | NSEventModifierFlagShift)]);
    assert([activeView handleKey:keyEvent(45, @"n", cmd)] && last.key == 'n');
    [field setMarkedText:@"に" selectedRange:NSMakeRange(1, 0) replacementRange:NSMakeRange(0, 0)];
    assert(field.hasMarkedText && lil_window_editor_is_composing());
    LilAXItem button = {.kind = LilAXButton, .id = 1};
    assert(![activeView activateAccessibilityItem:button]);
    assert(![activeView handleKey:keyEvent(45, @"n", cmd)]);
    LilField *owner = (LilField *)field.delegate;
    assert(![owner control:owner textView:field doCommandBySelector:@selector(insertTab:)]);
    assert(![owner control:owner textView:field doCommandBySelector:@selector(insertBacktab:)]);
    assert(last.key == 'n' && field.hasMarkedText);
    const float clip[] = {60, 51, 200, 11};
    lil_window_field(1, 50, 40, 240, 22, "", "Search", clip);
    assert(NSEqualRects(owner.frame, NSMakeRect(50, 40, 240, 22)));
    assert(NSEqualRects(visibleFrame(owner), NSMakeRect(60, 51, 200, 11)));
    assert(!NSIsEmptyRect(visibleFrame(field)) && NSContainsRect(visibleFrame(owner), visibleFrame(field)));
    assert([activeView accessibilityHitTest:screenPoint(90, 45)] != owner);
    assert([activeView accessibilityHitTest:screenPoint(90, 56)] == owner);
    assert(field == activeView.window.firstResponder);
    assert(last.key == 'n' && field.hasMarkedText && [field.string isEqual:@"にsplit"]);
    [field insertText:@"" replacementRange:field.markedRange];
    assert(!field.hasMarkedText && !lil_window_editor_is_composing());
    field.selectedRange = NSMakeRange(field.string.length, 0);
}

// Keep the document mounted while a separate search field owns the keyboard.
static void searchWhileEditing(NSTextView *body) {
    NSWindow *window = activeView.window;
    [body insertText:@"!" replacementRange:NSMakeRange(body.string.length, 0)];
    body.selectedRange = NSMakeRange(4, 2);
    assert(lil_window_focus_editor(false));
    lil_window_field(22, 40, 36, 260, 22, "find", "Search", NULL);
    NSTextView *field = (NSTextView *)window.firstResponder;
    assert(field != body && [field.string isEqual:@"find"]);
    assert(body.undoManager != field.undoManager && body.undoManager.canUndo);
    assert(activeView.accessibilityFocusedUIElement == field.delegate);
    assert(lil_window_focus_editor(false) && window.firstResponder == field);

    [field setMarkedText:@"に" selectedRange:NSMakeRange(1, 0) replacementRange:NSMakeRange(0, 0)];
    assert(lil_window_editor_is_composing() && field.hasMarkedText);
    NSString *before = body.string.copy;
    [body setAccessibilityFocused:YES];
    [body setAccessibilityValue:@"Keep composing"];
    [body setAccessibilitySelectedText:@"Keep composing"];
    assert(window.firstResponder == field && last.kind != LilActivateControl && [body.string isEqual:before]);
    assert(![window makeFirstResponder:body] && !lil_window_focus_editor(true));
    assert(lil_window_editor(13, 90, 80, 380, 200, NULL, 0, 1, NULL));
    assert(!lil_window_editor(13, 90, 80, 380, 200, (const uint8_t *)"new", 3, 2, NULL));
    lil_window_field(0, 0, 0, 0, 0, NULL, NULL, NULL);
    LilField *owner = (LilField *)field.delegate;
    assert(NSIsEmptyRect(visibleFrame(owner)) && NSIsEmptyRect(visibleFrame(field)));
    assert([activeView accessibilityHitTest:screenPoint(50, 42)] != owner);
    lil_window_field(23, 40, 36, 260, 22, "other", "Other field", NULL);
    assert(field.hasMarkedText && window.firstResponder == field && [field.string isEqual:@"にfind"]);
    lil_window_field(22, 40, 36, 260, 22, "find", "Search", NULL);
    assert(NSEqualRects(visibleFrame(owner), owner.frame));
    assert(field.hasMarkedText && window.firstResponder == field);
    assert(body.undoManager.canUndo && NSEqualRanges(body.selectedRange, NSMakeRange(4, 2)));

    [field insertText:@"二" replacementRange:field.markedRange];
    assert(!lil_window_editor_is_composing() && last.field_id == 22 && [query isEqual:@"二find"]);
    assert(lil_window_editor(13, 90, 80, 380, 200, (const uint8_t *)"new", 3, 2, NULL));
    assert([body.string isEqual:@"new"] && window.firstResponder == field);
    assert(last.field_id == 22 && [query isEqual:@"二find"]);
    lil_window_field(0, 0, 0, 0, 0, NULL, NULL, NULL);
    assert(lil_window_focus_editor(true) && window.firstResponder == body);
}

static void multiline(void) {
    const uint8_t initial[] = "one\n🌊\0two";
    const uint8_t model[] = "updated";
    assert(!lil_window_focus_editor(true) && !lil_window_set_editor_label("Body"));
    assert(lil_window_editor(12, 90, 80, 300, 180, initial, sizeof(initial) - 1, 1, NULL));
    assert(activeView.window.firstResponder == activeView);
    assert(lil_window_focus_editor(true));
    NSTextView *body = (NSTextView *)activeView.window.firstResponder;
    assert([body isKindOfClass:NSTextView.class] && body.string.length == 10);
    assert(activeView.accessibilityFocusedUIElement == body);
    assert(lil_window_set_editor_label("Body") && lil_window_set_editor_label("本文 📝"));
    assert([body.accessibilityLabel isEqual:@"本文 📝"]);
    assert([body.accessibilityIdentifier isEqual:@"lil.editor.12"]);
    assert(!editorRequests && lil_window_focus_editor(false));
    [body setAccessibilityFocused:YES];
    assert(editorRequests == 1 && activeView.window.firstResponder == body);
    [body setAccessibilityFocused:YES];
    assert(editorRequests == 1);
    [body insertText:@"!" replacementRange:NSMakeRange(body.string.length, 0)];
    assert(last.kind == LilEdit && last.key == LilFieldChanged && last.field_id == 12);
    assert(last.text_len == sizeof(initial) && [query isEqual:body.string]);

    body.selectedRange = NSMakeRange(4, 2);
    assert(lil_window_focus_editor(false) && activeView.window.firstResponder == activeView);
    assert(lil_window_editor(12, 90, 80, 420, 200, model, sizeof(model) - 1, 1, NULL));
    assert(activeView.window.firstResponder == activeView && [body.string isEqual:query]);
    assert(NSEqualRanges(body.selectedRange, NSMakeRange(4, 2)) && body.undoManager.canUndo);
    NSPoint here = [body convertPoint:NSMakePoint(24, 24) toView:nil];
    NSEvent *down = [NSEvent mouseEventWithType:NSEventTypeLeftMouseDown location:here
        modifierFlags:0 timestamp:0 windowNumber:activeView.window.windowNumber context:nil
        eventNumber:0 clickCount:1 pressure:0.5];
    // Keep the original line breaks, scroll offset and selection when the
    // document scrolls behind a header. Ignore clicks under the header.
    NSScrollView *editor = body.enclosingScrollView;
    NSSize container = body.textContainer.containerSize;
    NSPoint offset = editor.contentView.bounds.origin;
    const float clip[] = {120, 140, 300, 100};
    assert(lil_window_editor(12, 90, 80, 420, 200, NULL, 0, 1, clip));
    assert(NSEqualRects(editor.frame, NSMakeRect(90, 80, 420, 200)));
    assert(NSEqualRects(visibleFrame(editor), NSMakeRect(120, 140, 300, 100)));
    assert(NSEqualSizes(container, body.textContainer.containerSize));
    assert(NSEqualPoints(offset, editor.contentView.bounds.origin));
    assert(NSEqualRanges(body.selectedRange, NSMakeRange(4, 2)) && body.undoManager.canUndo);
    assert([activeView accessibilityHitTest:screenPoint(130, 90)] != body);
    assert([activeView accessibilityHitTest:screenPoint(130, 145)] == body);
    [activeView editorPressed:down];
    assert(editorRequests == 1);
    assert(lil_window_editor(12, 90, 80, 420, 200, NULL, 0, 1, NULL));
    assert(NSEqualRects(visibleFrame(editor), editor.frame));
    [activeView editorPressed:down];
    assert(last.kind == LilActivateControl && last.key == 12 && editorRequests == 2);
    assert(lil_window_focus_editor(true) && activeView.window.firstResponder == body);
    assert(![activeView handleKey:keyEvent(6, @"z", NSEventModifierFlagCommand)]);
    assert([activeView handleKey:keyEvent(45, @"n", NSEventModifierFlagCommand)]);
    assert(lil_window_focus_editor(true));
    assert(NSEqualRanges(body.selectedRange, NSMakeRange(4, 2)));
    NSEventModifierFlags cmd = NSEventModifierFlagCommand;
    assert([activeView.window performKeyEquivalent:keyEvent(6, @"z", cmd)]);
    assert(body.string.length == 10 && [body.string isEqual:query]);
    assert([activeView.window performKeyEquivalent:keyEvent(6, @"Z", cmd | NSEventModifierFlagShift)]);
    assert(body.string.length == 11 && [body.string isEqual:query]);
    body.selectedRange = NSMakeRange(4, 2);
    [body setMarkedText:@"じ" selectedRange:NSMakeRange(1, 0) replacementRange:body.selectedRange];
    assert(lil_window_editor_is_composing());
    assert(!lil_window_focus_editor(false) && activeView.window.firstResponder == body);
    assert(![activeView.window makeFirstResponder:activeView]);
    lil_window_field(22, 40, 36, 260, 22, "find", "Search", NULL);
    assert(body.hasMarkedText && activeView.window.firstResponder == body);
    assert(lil_window_set_editor_label("Body") && [body.accessibilityLabel isEqual:@"Body"]);
    assert(!lil_window_editor(12, 90, 80, 420, 200, model, sizeof(model) - 1, 2, NULL));
    assert(!lil_window_editor(13, 90, 80, 420, 200, model, sizeof(model) - 1, 1, NULL));
    assert(!lil_window_editor(0, 0, 0, 0, 0, NULL, 0, 0, NULL));
    assert(NSIsEmptyRect(visibleFrame(editor)) && body.hasMarkedText);
    assert(lil_window_editor(12, 90, 80, 420, 200, NULL, 0, 1, clip));
    assert(NSEqualRects(visibleFrame(editor), NSMakeRect(120, 140, 300, 100)));
    assert(body.hasMarkedText && activeView.window.firstResponder == body);
    [body insertText:@"字" replacementRange:body.markedRange];
    assert(!lil_window_editor_is_composing() && [body.string isEqual:query]);

    NSString *committed = query;
    assert(lil_window_editor(12, 90, 80, 420, 200, model, sizeof(model) - 1, 2, NULL));
    assert([body.string isEqual:@"updated"] && query == committed && body.undoManager.canUndo);
    assert(lil_window_editor(13, 90, 80, 420, 200, initial, sizeof(initial) - 1, 1, NULL));
    assert(activeView.window.firstResponder == activeView && lil_window_focus_editor(true));
    NSTextView *next = (NSTextView *)activeView.window.firstResponder;
    assert(next != body && !next.undoManager.canUndo && next.string.length == 10);
    [body setAccessibilityFocused:YES];
    assert(activeView.window.firstResponder == next && editorRequests == 2);
    assert([next.accessibilityIdentifier isEqual:@"lil.editor.13"]);
    searchWhileEditing(next);

    // Assistive clients can edit directly without first requesting focus.
    assert(lil_window_focus_editor(false));
    [next setAccessibilityValue:@"Text"];
    assert(editorRequests == 3 && last.kind == LilEdit && last.field_id == 13 && [query isEqual:@"Text"]);
    next.selectedRange = NSMakeRange(0, 4);
    assert(lil_window_focus_editor(false));
    [next setAccessibilitySelectedText:@"文字"];
    assert(editorRequests == 4 && last.kind == LilEdit && last.field_id == 13 && [query isEqual:@"文字"]);
    assert(lil_window_editor(0, 0, 0, 0, 0, NULL, 0, 0, NULL));
    assert(activeView.window.firstResponder == activeView);
}

static void events(void) {
    editMenu();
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

    // Deliver a queued gesture in one turn. Preserve both the 100 ms drag
    // and the final 5 ms at rest, even after a more recent key callback.
    double start = CACurrentMediaTime() - 0.125;
    pointer(NSEventTypeLeftMouseDown, 140, 12, start);
    assert(last.kind == LilMouseDown && fabs(last.time - start) < 1e-6);
    pointer(NSEventTypeLeftMouseDragged, -200, 701, start + 0.100);
    assert(last.kind == LilMouseDragged && fabs(last.time - start - 0.100) < 1e-6);
    pointer(NSEventTypeLeftMouseUp, -200, 701, start + 0.105);
    assert(last.kind == LilMouseUp && fabs(last.time - start - 0.105) < 1e-6);

    // Synthetic events can lack a usable timestamp. A future event must
    // never advance the app's clock past the next real pointer sample.
    double invalid[] = {0, -1, NAN, INFINITY, CACurrentMediaTime() + 60};
    for (size_t i = 0; i < sizeof(invalid) / sizeof(*invalid); ++i) {
        double before = CACurrentMediaTime();
        [activeView deliver:(LilEvent){.kind = LilMouseMoved, .time = invalid[i]}];
        assert(last.time >= before && last.time <= CACurrentMediaTime());
    }
    [activeView windowDidResignKey:[NSNotification notificationWithName:NSWindowDidResignKeyNotification object:activeView.window]];
    assert(last.kind == LilCancel);
    BOOL current = NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    [activeView setReduceMotion:!current];
    assert(last.kind == LilMotionPreference && last.reduce_motion != current);
    [activeView motionChanged:nil];
    assert(last.kind == LilMotionPreference && last.reduce_motion == current);

    lil_window_field(1, 50, 40, 200, 22, "split", "Search", NULL);
    NSTextView *editor = (NSTextView *)activeView.window.firstResponder;
    assert([editor isKindOfClass:NSTextView.class]);
    navigation(editor);
    [editor insertText:@" down" replacementRange:NSMakeRange(NSNotFound, 0)];
    assert(last.kind == LilEdit && last.field_id == 1 && last.key == LilFieldChanged && [query isEqual:@"split down"]);
    editor.selectedRange = NSMakeRange(2, 3);
    lil_window_field(1, 50, 40, 260, 22, "split down", "Search", NULL);
    assert(editor == activeView.window.firstResponder && [editor.string isEqual:query]);
    assert(NSEqualRanges(editor.selectedRange, NSMakeRange(2, 3)));
    // Test a model clear in its own editing session.
    lil_window_field(2, 50, 40, 260, 22, "split down", "Search", NULL);
    editor = (NSTextView *)activeView.window.firstResponder;
    [editor doCommandBySelector:@selector(cancelOperation:)];
    assert(last.kind == LilEdit && last.key == LilFieldCancel);
    lil_window_field(2, 50, 40, 260, 22, "", "Search", NULL);
    assert(editor == activeView.window.firstResponder && editor.string.length == 0);
    assert(last.key == LilFieldCancel && [query isEqual:@"split down"]);
    assert([activeView.window performKeyEquivalent:keyEvent(6, @"z", cmd)]);
    assert([editor.string isEqual:@"split down"] && [editor.string isEqual:query] && last.key == LilFieldChanged);
    assert([activeView.window performKeyEquivalent:keyEvent(6, @"Z", cmd | shift)]);
    assert(editor.string.length == 0 && query.length == 0 && last.key == LilFieldChanged);
    lil_window_field(2, 50, 40, 260, 22, "探す 🔎", "Search", NULL);
    assert([editor.string isEqual:@"探す 🔎"] && query.length == 0);

    // Without managed focus the value is still an initial seed only.
    activeView.managedFocus = NO;
    lil_window_field(5, 40, 245, 440, 22, "See you", "Reply", NULL);
    editor = (NSTextView *)activeView.window.firstResponder;
    [editor insertText:@" at noon" replacementRange:NSMakeRange(NSNotFound, 0)];
    assert(last.field_id == 5 && [query isEqual:@"See you at noon"]);
    editor.selectedRange = NSMakeRange(4, 3);
    lil_window_field(5, 40, 215, 300, 22, "See you", "Reply", NULL);
    assert(editor == activeView.window.firstResponder && [editor.string isEqual:query]);
    assert(NSEqualRanges(editor.selectedRange, NSMakeRange(4, 3)));
    [editor.undoManager undo];
    assert([editor.string isEqual:@"See you"]);
    lil_window_field(0, 0, 0, 0, 0, NULL, NULL, NULL);
    assert(activeView.window.firstResponder == activeView);
    activeView.managedFocus = YES;
    multiline();
    [activeView.window setContentSize:NSMakeSize(1050, 700)];
}

static bool frame(void *context, double now, float width, float height, float scale, void *p) {
    id<CAMetalDrawable> drawable = (__bridge id<CAMetalDrawable>)p;
    assert(!NSApp.active && !NSApp.keyWindow && activeView.window.alphaValue == 0);
    assert(drawable.texture.width == width * scale && drawable.texture.height == height * scale);
    NSView *surface = activeView.subviews.firstObject;
    assert([surface.layer isKindOfClass:CAMetalLayer.class]);
    assert(drawable.layer == surface.layer && drawable.layer.presentsWithTransaction);
    assert(surface.subviews.count == 0 && NSEqualRects(surface.frame, activeView.bounds));
    assert(![surface hitTest:NSMakePoint(10, 10)]);
    assert(![activeView.layer isKindOfClass:CAMetalLayer.class]);
    [drawable present];
    frames++;
    if (frames == 1) {
        LilAppearance light, dark, current;
        _Static_assert(sizeof(LilAppearance) == 76, "Appearance must match Rust");
        LilResolveAppearance([NSAppearance appearanceNamed:NSAppearanceNameAqua], &light);
        LilResolveAppearance([NSAppearance appearanceNamed:NSAppearanceNameDarkAqua], &dark);
        assert(!light.dark && dark.dark && dark.colors[3][0] > light.colors[3][0]);
        assert(lil_window_appearance(&current) && current.body > 0 && current.caption > 0);
        assert(width == 820 && height == 560);
        NSWindow *window = activeView.window;
        assert(window.ignoresMouseEvents && !window.keyWindow);
        assert(window.styleMask & NSWindowStyleMaskResizable);
        assert(NSEqualSizes(window.contentMinSize, NSMakeSize(380, 260)));
        assert([window.title isEqual:@"手紙 ✉️"]);
        NSMenu *bar = applicationMenu(window, NO);
        assert(bar.numberOfItems == 1);
        NSMenu *menu = bar.itemArray.firstObject.submenu;
        assert([menu.title isEqual:window.title]);
        NSMenuItem *quit = menu.itemArray.firstObject;
        assert([quit.title isEqual:@"Quit 手紙 ✉️"] && [quit.keyEquivalent isEqual:@"q"]);
        assert(quit.action == @selector(performClose:) && quit.target == window);
        dispatch_async(dispatch_get_main_queue(), ^{ events(); });
    } else if (frames == 2) {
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
            LilAppearance before;
            assert(lil_window_appearance(&before));
            expectDark = !before.dark;
            activeView.appearance = [NSAppearance appearanceNamed:
                expectDark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
        });
    } else if (frames == 3) {
        LilAppearance after;
        assert(lil_window_appearance(&after) && after.dark == expectDark);
        form(NO, "");
        dispatch_async(dispatch_get_main_queue(), ^{
            assert([activeView waitingForInput]);
            NSSwitch *toggle = [activeView viewWithTag:70];
            assert(toggle && toggle.state == NSControlStateValueOff);
            NSRect frame = toggle.frame, clip = toggle.superview.frame;
            // Tab updates state and moves focus before the next keystroke.
            // Neither the switch nor its clip may jump ahead of the canvas.
            NSTextView *first = (NSTextView *)activeView.window.firstResponder;
            [first interpretKeyEvents:@[keyEvent(48, @"\t", 0)]];
            assert(frames == 3 && toggle.state == NSControlStateValueOn);
            assert(NSEqualRects(toggle.frame, frame) && NSEqualRects(toggle.superview.frame, clip));
            NSTextView *next = (NSTextView *)activeView.window.firstResponder;
            [next insertText:@"b" replacementRange:NSMakeRange(1, 0)];
            assert(last.kind == LilEdit && last.field_id == 61 && [query isEqual:@"ab"]);
        });
    } else {
        assert(frames == 4);
        NSSwitch *toggle = [activeView viewWithTag:70];
        CGFloat y = NSMinY(toggle.frame);
        form(YES, query.UTF8String);
        assert(NSMinY(toggle.frame) == y - 30 && NSMinY(toggle.superview.frame) == 120);
        dispatch_async(dispatch_get_main_queue(), ^{
            assert([activeView waitingForInput]);
            dispatch_async(dispatch_get_global_queue(QOS_CLASS_DEFAULT, 0), ^{ lil_window_wake(); });
        });
    }
    return false;
}

static void previewClippedDocument(void) {
    const float full[] = {10, 10, 180, 90, 10, 10, 180, 90};
    const float clip[] = {10, 10, 180, 90, 30, 35, 90, 48};
    const char *text = "First line\nSecond line\nThird line";
    for (unsigned scale = 1; scale <= 2; ++scale) {
        unsigned w = 200 * scale, h = 120 * scale;
        uint32_t *reference = calloc(w * h, sizeof(*reference));
        uint32_t *actual = calloc(w * h, sizeof(*actual));
        assert(lil_preview_controls(NULL, 0, (uint8_t *)reference, w, h, scale, false, full, text));
        assert(lil_preview_controls(NULL, 0, (uint8_t *)actual, w, h, scale, false, clip, text));
        bool ink = false;
        for (unsigned y = 0; y < h; ++y) {
            for (unsigned x = 0; x < w; ++x) {
                bool visible = x >= 30 * scale && x < 120 * scale && y >= 35 * scale && y < 83 * scale;
                unsigned i = y * w + x;
                assert(actual[i] == (visible ? reference[i] : 0));
                if (actual[i]) ink = true;
            }
        }
        assert(ink);
        free(reference);
        free(actual);
    }
}

int main(void) {
    @autoreleasepool {
        [MenuTestApp sharedApplication];
        clipboardWrites();
        previewClippedDocument();
        LilWindowOptions options = {
            .title = "手紙 ✉️", .width = 820, .height = 560,
            .min_width = 380, .min_height = 260, .smoke_ms = 1800, .managed_focus = true,
            .system_editor = true, .defer_layout = true,
        };
        LilWindowOptions invalid = options;
        invalid.title = "\xff";
        assert(lil_window_run(NULL, NULL, invalid, input, frame) == 1);
        assert(!activeView && !frames && !resizes);
        int status = lil_window_run(NULL, NULL, options, input, frame);
        assert(!NSApp.active && !NSApp.keyWindow && !activeView && !status);
        LilAppearance after;
        assert(!lil_window_appearance(&after));
        assert(frames == 4 && resizes >= 2 && wakeups == 1);
        lil_window_wake();
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.05]];
        assert(wakeups == 1);
    }
}
