// A real native text system in a hidden window. No event tap or pasteboard.
#import "../native/editor.h"
#include <assert.h>

@interface Host : NSView @end
@implementation Host
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
@end

// Never access the system pasteboard, even through synthetic events.
@interface MockTextView : NSTextView
@property(nonatomic) unichar action;
@end
@implementation MockTextView
- (void)copy:(id)sender { self.action = 'c'; }
- (void)cut:(id)sender { self.action = 'x'; }
- (void)pasteAsPlainText:(id)sender { self.action = 'v'; }
@end

@interface MockEditor : LilEditor
@property(nonatomic) MockTextView *mock;
@end
@implementation MockEditor
- (NSTextView *)textView { return self.mock; }
@end

static void clipboardShortcuts(Host *host) {
    MockEditor *editor = [[MockEditor alloc] initWithFrame:host.bounds text:@"" onChange:^(__unused NSString *s) {}];
    editor.mock = [[MockTextView alloc] initWithFrame:host.bounds];
    [host addSubview:editor];
    editor.documentView = editor.mock;
    assert([host.window makeFirstResponder:editor.mock]);
    for (NSString *key in @[@"c", @"x", @"v"]) {
        NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
            modifierFlags:NSEventModifierFlagCommand timestamp:0 windowNumber:host.window.windowNumber
            context:nil characters:key charactersIgnoringModifiers:key isARepeat:NO keyCode:0];
        assert([editor performKeyEquivalent:event] && editor.mock.action == [key characterAtIndex:0]);
    }
    [host.window makeFirstResponder:host];
    [editor close];
}

static void shortcut(NSWindow *window, NSString *key, BOOL shift) {
    NSEventModifierFlags flags = NSEventModifierFlagCommand | (shift ? NSEventModifierFlagShift : 0);
    NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:flags timestamp:0 windowNumber:window.windowNumber context:nil
        characters:key charactersIgnoringModifiers:key isARepeat:NO keyCode:[key isEqual:@"a"] ? 0 : 6];
    assert([window performKeyEquivalent:event]);
}

static void resetDuringTyping(Host *host) {
    __block NSString *reported;
    LilEditor *editor = [[LilEditor alloc] initWithFrame:host.bounds text:@"Sample"
        onChange:^(NSString *text) { reported = text; }];
    [host addSubview:editor];
    NSTextView *view = editor.textView;
    assert([host.window makeFirstResponder:view]);
    NSUndoManager *history = view.undoManager;

    // Do not return to the run loop between typing, Reset and Command-Z.
    [view insertText:@"a" replacementRange:NSMakeRange(6, 0)];
    [view insertText:@"b" replacementRange:NSMakeRange(7, 0)];
    assert([reported isEqual:@"Sampleab"] && history.groupsByEvent && history.groupingLevel == 1);
    assert([editor replaceText:@"Sample"] && [reported isEqual:@"Sampleab"]);
    shortcut(host.window, @"z", NO);
    assert([view.string isEqual:@"Sampleab"] && [reported isEqual:view.string]);
    shortcut(host.window, @"z", NO);
    assert([view.string isEqual:@"Sample"] && !history.canUndo);
    shortcut(host.window, @"Z", YES);
    assert([view.string isEqual:@"Sampleab"]);
    shortcut(host.window, @"Z", YES);
    assert([view.string isEqual:@"Sample"] && !history.canRedo);

    // Typing on either side of another replacement still groups normally.
    assert(history.groupsByEvent && !history.groupingLevel);
    [view insertText:@"x" replacementRange:NSMakeRange(6, 0)];
    [view insertText:@"y" replacementRange:NSMakeRange(7, 0)];
    assert([editor replaceText:@"Reset"]);
    [view insertText:@"1" replacementRange:NSMakeRange(5, 0)];
    [view insertText:@"2" replacementRange:NSMakeRange(6, 0)];
    shortcut(host.window, @"z", NO);
    assert([view.string isEqual:@"Reset"]);
    shortcut(host.window, @"z", NO);
    assert([view.string isEqual:@"Samplexy"]);
    shortcut(host.window, @"z", NO);
    assert([view.string isEqual:@"Sample"] && [reported isEqual:view.string]);
    [editor close];
}

static CGFloat layoutHeight(NSTextView *view) {
    [view.layoutManager ensureLayoutForTextContainer:view.textContainer];
    return [view.layoutManager usedRectForTextContainer:view.textContainer].size.height;
}

int main(void) {
    @autoreleasepool {
        [NSApplication.sharedApplication setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [NSApp finishLaunching];
        NSRect bounds = NSMakeRect(0, 0, 820, 520);
        NSWindow *window = [[NSWindow alloc] initWithContentRect:bounds
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        window.releasedWhenClosed = NO;
        Host *host = [[Host alloc] initWithFrame:bounds];
        window.contentView = host;
        __block unsigned changes = 0;
        __block NSString *last = nil;
        NSString *original = @"🌊\nA new note";
        LilEditor *editor = [[LilEditor alloc] initWithFrame:NSMakeRect(20, 30, 600, 200)
            text:original onChange:^(NSString *value) {
                assert(NSThread.isMainThread && !window.visible && !NSApp.active && !NSApp.keyWindow);
                changes++;
                last = value;
            }];
        [host addSubview:editor];
        NSTextView *view = editor.textView;
        assert([window makeFirstResponder:view] && window.firstResponder == view);
        assert(editor.documentView == view && view.editable && !view.richText && view.allowsUndo);
        assert(!view.undoManager.canUndo && view.textContainer.widthTracksTextView);
        assert(view.textContainerInset.width > 0 && view.textContainerInset.height > 0);
        assert(editor.hasVerticalScroller && !editor.hasHorizontalScroller);
        [view insertText:@"\n📝" replacementRange:NSMakeRange(original.length, 0)];
        assert(changes == 1 && [last isEqual:@"🌊\nA new note\n📝"]);
        [view breakUndoCoalescing];
        view.selectedRange = NSMakeRange(0, 2);
        for (unsigned i = 0; i < 20; i++) {
            editor.frame = NSMakeRect(10 + i, 40, 310 + i, 130);
            assert(NSEqualRanges(view.selectedRange, NSMakeRange(0, 2)));
        }
        assert(changes == 1 && view.undoManager.canUndo);
        shortcut(window, @"z", NO);
        assert(changes == 2 && [last isEqual:original] && [view.string isEqual:original]);
        shortcut(window, @"Z", YES);
        assert(changes == 3 && [last isEqual:@"🌊\nA new note\n📝"]);
        shortcut(window, @"a", NO);
        assert(NSEqualRanges(view.selectedRange, NSMakeRange(0, view.string.length)));

        // Keep the candidate rect, selection and marked text alive through layout.
        [view setMarkedText:@"じ" selectedRange:NSMakeRange(1, 0) replacementRange:NSMakeRange(3, 1)];
        assert(view.hasMarkedText && changes == 3);
        NSRange selection = view.selectedRange;
        NSRect before = [view firstRectForCharacterRange:view.markedRange actualRange:NULL];
        editor.frame = NSMakeRect(89, 65, 400, 160);
        NSRect after = [view firstRectForCharacterRange:view.markedRange actualRange:NULL];
        assert(fabs(after.origin.x - before.origin.x - 60) < 1);
        assert(fabs(after.origin.y - before.origin.y + 25) < 1);
        assert(![editor replaceText:@"stale"]);
        assert(view.hasMarkedText && NSEqualRanges(view.selectedRange, selection));
        [view insertText:@"字" replacementRange:view.markedRange];
        assert(changes == 4 && !view.hasMarkedText && [last isEqual:@"🌊\n字 new note\n📝"]);

        NSString *prior = last;
        NSString *body = [@"wrap these words " stringByPaddingToLength:1800
            withString:@"wrap these words " startingAtIndex:0];
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
        assert([editor replaceText:body] && changes == 4 && [view.string isEqual:body]);
        CGFloat wideHeight = layoutHeight(view);
        editor.frame = NSMakeRect(89, 65, 200, 160);
        CGFloat narrowHeight = layoutHeight(view);
        assert(narrowHeight > wideHeight && wideHeight > editor.contentSize.height);
        [view scrollRangeToVisible:NSMakeRange(body.length, 0)];
        assert(editor.contentView.bounds.origin.y > 0);
        shortcut(window, @"z", NO);
        assert(changes == 5 && [last isEqual:prior] && [view.string isEqual:prior]);
        shortcut(window, @"Z", YES);
        assert(changes == 6 && [last isEqual:body] && [view.string isEqual:body]);

        // Several agent requests may arrive before the run loop returns.
        // Each successful edit should be individually reversible.
        assert([editor replaceText:@"First draft"]);
        assert([editor replaceText:@"Second draft"]);
        assert(changes == 6 && [view.string isEqual:@"Second draft"]);
        shortcut(window, @"z", NO);
        assert(changes == 7 && [last isEqual:@"First draft"]);
        shortcut(window, @"z", NO);
        assert(changes == 8 && [last isEqual:body]);

        [view setMarkedText:@"に" selectedRange:NSMakeRange(1, 0) replacementRange:NSMakeRange(0, 1)];
        [editor close];
        assert(changes == 8 && window.firstResponder == host && !editor.superview);
        resetDuringTyping(host);
        clipboardShortcuts(host);
        assert(!window.visible && !NSApp.active && !NSApp.keyWindow);
        [window close];
    }
}
