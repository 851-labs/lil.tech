#import "../native/field.h"
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>
#include <assert.h>

@interface Host : NSView @end
@implementation Host
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
@end

// Record editor messages without calling any pasteboard method.
@interface MockEditor : NSTextView
@property(nonatomic) char lastAction;
@end
@implementation MockEditor
- (void)copy:(id)sender { self.lastAction = 'c'; }
- (void)cut:(id)sender { self.lastAction = 'x'; }
- (void)paste:(id)sender { self.lastAction = 'v'; }
@end
@interface MockField : LilField
@property(nonatomic,strong) MockEditor *mockEditor;
@end
@implementation MockField
- (NSText *)currentEditor { return self.mockEditor; }
@end

static NSString *last;
static unsigned count,kind;
static void onField(void *context,uint32_t event,const char *value) {
    assert(NSThread.isMainThread && !NSApp.active && !NSApp.keyWindow && value);
    kind=event;
    last=[NSString stringWithUTF8String:value];
    count++;
}
static BOOL equivalent(NSWindow *window, NSString *key, unsigned short code, BOOL shift) {
    return [window performKeyEquivalent:[NSEvent keyEventWithType:NSEventTypeKeyDown
        location:NSZeroPoint modifierFlags:NSEventModifierFlagCommand|(shift ? NSEventModifierFlagShift:0)
        timestamp:4 windowNumber:window.windowNumber context:nil characters:key charactersIgnoringModifiers:key isARepeat:NO keyCode:code]];
}
int main(){@autoreleasepool {
    NSApplication *app=NSApplication.sharedApplication;
    [app setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [app finishLaunching];
    NSRect bounds = NSMakeRect(0,0,800,480);
    NSWindow *w=[[NSWindow alloc] initWithContentRect:bounds styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskFullSizeContentView backing:NSBackingStoreBuffered defer:NO];
    w.releasedWhenClosed = NO;
    Host *host=[[Host alloc] initWithFrame:bounds];
    CAMetalLayer *layer=CAMetalLayer.layer;
    layer.device=MTLCreateSystemDefaultDevice();
    host.layer=layer;
    host.wantsLayer=YES;
    w.contentView=host;
    [w makeFirstResponder:host];
    assert(!w.visible && !NSApp.active && !NSApp.keyWindow);
    LilField *field=[[LilField alloc] initWithContext:NULL callback:onField];
    NSRect frame=NSMakeRect(20,80,300,24);
    [field showIn:host frame:frame text:@"a 🐈" placeholder:@"Find"];
    NSTextView *editor=(NSTextView*)field.currentEditor;
    [host layoutSubtreeIfNeeded];
    [w display];
    assert(host.layer==layer && field.layer && field.layer.superlayer==layer);
    assert(editor && w.firstResponder==editor && field.editable && field.selectable);
    id focused = w.accessibilityFocusedUIElement;
    assert([[focused accessibilityRole] isEqual:NSAccessibilityTextFieldRole]);
    assert([[focused accessibilityLabel] isEqual:@"Find"]);
    assert(![field control:field textView:editor doCommandBySelector:@selector(insertTab:)]);
    assert(![field control:field textView:editor doCommandBySelector:@selector(insertBacktab:)]);
    assert(editor.allowsUndo && editor.undoManager);
    assert(NSEqualRanges(editor.selectedRange,NSMakeRange(4,0)));
    NSRange here=NSMakeRange(NSNotFound,0);
    [editor insertText:@" 🐩" replacementRange:here];
    assert(kind==LilFieldChanged && [last isEqualToString:@"a 🐈 🐩"]);
    [editor breakUndoCoalescing];
    assert(equivalent(w,@"z",6,NO));
    assert([editor.string isEqualToString:@"a 🐈"] && [last isEqualToString:editor.string] && count==2);
    assert(equivalent(w,@"Z",6,YES));
    assert([editor.string isEqualToString:@"a 🐈 🐩"] && [last isEqualToString:editor.string] && count==3);
    assert(equivalent(w,@"a",0,NO));
    assert(NSEqualRanges(editor.selectedRange,NSMakeRange(0,editor.string.length)));
    editor.selectedRange=NSMakeRange(2,2);
    for(int i=0;i<120;i++) {
        frame=NSMakeRect(42+i/4,70+i/5,350+i,22);
        [field showIn:host frame:frame text:@"stale" placeholder:@"Find"];
        assert(editor==field.currentEditor && [editor.string isEqualToString:@"a 🐈 🐩"]);
        assert(NSEqualRanges(editor.selectedRange,NSMakeRange(2,2)));
    }
    [editor setMarkedText:@"じ" selectedRange:NSMakeRange(1,0) replacementRange:here];
    assert(editor.hasMarkedText && [editor.string isEqualToString:@"a じ 🐩"] && count==3);
    assert(![field control:field textView:editor doCommandBySelector:@selector(insertNewline:)]);
    assert(![field control:field textView:editor doCommandBySelector:@selector(cancelOperation:)]);
    assert(![field control:field textView:editor doCommandBySelector:@selector(moveUp:)]);
    assert(![field control:field textView:editor doCommandBySelector:@selector(moveDown:)]);
    NSRect before=[editor firstRectForCharacterRange:editor.markedRange actualRange:NULL];
    NSRange selection=editor.selectedRange;
    field.frame=NSMakeRect(frame.origin.x+60,frame.origin.y+20,frame.size.width-90,22);
    NSRect after=[editor firstRectForCharacterRange:editor.markedRange actualRange:NULL];
    assert(editor==field.currentEditor && editor.hasMarkedText && NSEqualRanges(editor.selectedRange,selection));
    assert(fabs(after.origin.x-before.origin.x-60)<1 && fabs(after.origin.y-before.origin.y+20)<1);
    [editor insertText:@"字" replacementRange:editor.markedRange];
    assert(!editor.hasMarkedText && [last isEqualToString:@"a 字 🐩"]);
    [editor doCommandBySelector:@selector(insertNewline:)];
    assert(kind==LilFieldSubmit);
    [editor doCommandBySelector:@selector(moveUp:)];
    assert(kind==LilFieldUp);
    [editor doCommandBySelector:@selector(moveDown:)];
    assert(kind==LilFieldDown);
    [editor doCommandBySelector:@selector(cancelOperation:)];
    assert(kind==LilFieldCancel);
    [field close];
    assert(!field.superview && w.firstResponder==host && !field.currentEditor);
    [field showIn:host frame:frame text:@"new" placeholder:@"Write"];
    editor=(NSTextView*)field.currentEditor;
    assert([editor.string isEqualToString:@"new"]);
    assert([[w.accessibilityFocusedUIElement accessibilityLabel] isEqual:@"Write"]);
    assert(!editor.undoManager.canUndo);
    [editor setMarkedText:@"日本" selectedRange:NSMakeRange(2,0) replacementRange:here];
    unsigned prior=count;
    [editor unmarkText];
    assert([last isEqualToString:@"new日本"] && prior+1 == count);
    [editor setMarkedText:@"に" selectedRange:NSMakeRange(1,0) replacementRange:here];
    prior=count;
    [field close];
    assert(prior==count);

    // Consecutive live filters can arrive before the next AppKit event.
    field.managedFocus = YES;
    [field showIn:host frame:frame text:@"high" placeholder:@"Search"];
    editor = (NSTextView *)field.currentEditor;
    [field syncText:@"theme"];
    [field syncText:@"compact"];
    assert([editor.string isEqual:@"compact"] && count == prior);
    assert(equivalent(w, @"z", 6, NO));
    assert([editor.string isEqual:@"theme"] && [last isEqual:editor.string] && count == prior + 1);
    assert(equivalent(w, @"Z", 6, YES));
    assert([editor.string isEqual:@"compact"] && [last isEqual:editor.string] && count == prior + 2);
    [field close];

    MockField *mock = [[MockField alloc] initWithContext:NULL callback:onField];
    mock.mockEditor = [[MockEditor alloc] initWithFrame:NSMakeRect(0,0,100,20)];
    for (NSString *key in @[@"c", @"x", @"v"]) {
        NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyDown
            location:NSZeroPoint modifierFlags:NSEventModifierFlagCommand
            timestamp:4 windowNumber:0 context:nil characters:key
            charactersIgnoringModifiers:key isARepeat:NO keyCode:0];
        assert([mock performKeyEquivalent:event]);
        assert(mock.mockEditor.lastAction == [key characterAtIndex:0]);
    }
    assert(!w.visible && !NSApp.active && !NSApp.keyWindow);
    [w close];
}}
