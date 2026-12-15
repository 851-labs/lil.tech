// Linked only into temporary smoke binaries. Exercise the actual app model
// and field editor on the main thread, with no events sent to other apps.
#import <AppKit/AppKit.h>
#include <assert.h>

@interface NSView (LilTest)
- (BOOL)handleKey:(NSEvent *)event;
@end

static NSEvent *key(NSWindow *w, unsigned short code, NSString *text, NSEventModifierFlags flags) {
    return [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:flags timestamp:0 windowNumber:w.windowNumber context:nil
        characters:text charactersIgnoringModifiers:text isARepeat:NO keyCode:code];
}

static NSTextView *editor(NSWindow *w) {
    assert([w.firstResponder isKindOfClass:NSTextView.class]);
    return (NSTextView *)w.firstResponder;
}

static void settings(NSWindow *w) {
    NSTextView *field = editor(w);
    assert(field.isFieldEditor);
    assert([[w.accessibilityFocusedUIElement accessibilityLabel] isEqual:@"Search settings"]);
    [field insertText:@"contrast" replacementRange:NSMakeRange(0, 0)];
    [field interpretKeyEvents:@[key(w, 53, @"\x1b", 0)]];
    [w sendEvent:key(w, 0, @"a", 0)];
    assert([editor(w).string isEqual:@"a"]);

    // Reopen from the Rust model to check that the edit reached the app.
    [field interpretKeyEvents:@[key(w, 48, @"\t", 0)]];
    assert(w.firstResponder == w.contentView);
    assert([w.contentView handleKey:key(w, 48, @"\x19", NSEventModifierFlagShift)]);
    assert([editor(w).string isEqual:@"a"]);
}

static void notes(NSWindow *w) {
    NSEventModifierFlags cmd = NSEventModifierFlagCommand;
    // Press Pin through accessibility to move focus out of the document.
    // A direct edit must reach the app before we switch notes on the same frame.
    NSTextView *body = editor(w);
    assert(!body.isFieldEditor);
    id pin = nil;
    for (id child in w.contentView.accessibilityChildren)
        if ([[child accessibilityIdentifier] isEqual:@"lil.button.2"]) pin = child;
    assert(pin && [pin accessibilityPerformPress] && w.firstResponder == w.contentView);
    [body setAccessibilityValue:@"A changed note"];
    assert(editor(w) == body);
    assert([w.contentView handleKey:key(w, 30, @"]", cmd)]);
    assert([w.contentView handleKey:key(w, 33, @"[", cmd)]);
    assert([editor(w).string isEqual:@"A changed note"]);

    NSTextView *old = editor(w);
    assert([w.contentView handleKey:key(w, 45, @"n", cmd)]);
    [w sendEvent:key(w, 0, @"a", 0)];
    assert(editor(w) != old && [editor(w).string isEqual:@"a"]);

    // Leave and return, rebuilding the text view from the selected note.
    assert([w.contentView handleKey:key(w, 30, @"]", cmd)]);
    assert([w.contentView handleKey:key(w, 33, @"[", cmd)]);
    assert([editor(w).string isEqual:@"a"]);
}

static void check(void) {
    static BOOL requestedSearch;
    for (NSWindow *w in NSApp.windows) {
        BOOL search = [w.title isEqual:@"Settings"];
        if (!search && ![w.title isEqual:@"Notes"]) continue;
        assert(!NSApp.active && !NSApp.keyWindow && w.ignoresMouseEvents && w.alphaValue == 0);
        if (!w.contentView.accessibilityChildren.count) break;
        if (search && !requestedSearch) {
            requestedSearch = YES;
            id proxy = nil;
            for (id child in w.contentView.accessibilityChildren)
                if ([[child accessibilityIdentifier] isEqual:@"lil.field.1"]) proxy = child;
            assert([[proxy accessibilityRole] isEqual:NSAccessibilityTextFieldRole]);
            assert([[proxy accessibilityLabel] isEqual:@"Search settings"]);
            assert([[proxy accessibilityValue] isEqual:@""]);
            assert([w.contentView handleKey:key(w, 48, @"\t", 0)]);
            // Once AppKit takes over, a second action on the old field is stale.
            assert(![proxy accessibilityPerformPress] && ![proxy accessibilityValue]);
            break;
        }
        if (![w.firstResponder isKindOfClass:NSTextView.class]) break;
        // No display frame may intervene between the command and typing.
        if (search) settings(w);
        else notes(w);
        assert(!NSApp.active && !NSApp.keyWindow);
        puts("rapid input passed");
        [w close];
        return;
    }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 15 * NSEC_PER_MSEC),
                   dispatch_get_main_queue(), ^{ check(); });
}

__attribute__((constructor)) static void start(void) {
    dispatch_async(dispatch_get_main_queue(), ^{ check(); });
}
