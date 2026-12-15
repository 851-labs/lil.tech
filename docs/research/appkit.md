[Engine notes](../README.md) / [Research](README.md)

# AppKit

AppKit is the macOS framework that manages windows, views, menus and input. A Rust app can use AppKit to open a window and draw all of its own tabs and panes inside a single `NSView`. AppKit then knows about the window and that one view. Our code has to keep track of the individual tabs. [[1]](#ref-1)

**On this page**

- [How a click reaches a tab](#how-a-click-reaches-a-tab)
- [Keyboard focus](#keyboard-focus)
- [Text input while a pane moves](#text-input-while-a-pane-moves)
- [AppKit, Core Animation and SwiftUI](#appkit-core-animation-and-swiftui)
- [When the display shows a frame](#when-the-display-shows-a-frame)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How a click reaches a tab

When you press the mouse button, AppKit finds the view under the pointer. That view normally receives the rest of the drag and the release, even if the pointer leaves it. The first click in an inactive window may just activate the window. A view can opt into receiving that click with `acceptsFirstMouse`. [[1]](#ref-1)

Inside our view, we check the tab rectangles from front to back. We save the ID of the tab you pressed and how far inside it you clicked. As you drag across other tabs, the drop position can change while the same tab stays under the pointer.

The coordinates depend on which view you’re asking. I put a view with its origin at the top left inside a parent with its origin at the bottom left. The same point was (80, 190) in the parent and (30, 20) in the child. [[2]](#ref-2)

| Test | Coordinates | Result |
| --- | --- | --- |
| AppKit hitTest | Parent (80, 190) | Inside |
| AppKit hitTest | Child (30, 20) | Outside |
| Rust rectangle check | Child (30, 20) | Inside |

`hitTest` expects coordinates in the parent view. Our rectangle check uses coordinates inside the child. We can convert the point when the mouse event enters Rust and keep the original `NSEvent.timestamp` to calculate drag velocity. [[2]](#ref-2) [[3]](#ref-3)

<details>
<summary>Objective-C example for hit testing</summary>

I ran all three examples in hidden windows on macOS 27.2.1. Save each as `test.m` and run `xcrun clang -fobjc-arc test.m -framework AppKit -o test && ./test`.

```objective-c
#import <AppKit/AppKit.h>
#include <assert.h>
@interface Stage : NSView @end
@implementation Stage
- (BOOL)isFlipped { return YES; }
@end
int main(){@autoreleasepool {
    [NSApplication sharedApplication];
    NSWindow *w=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,480,270) styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    w.releasedWhenClosed=NO;
    Stage *stage=[[Stage alloc] initWithFrame:NSMakeRect(50,30,340,180)];
    NSView *tab=[[NSView alloc] initWithFrame:NSMakeRect(10,10,120,30)];
    [w.contentView addSubview:stage];
    [stage addSubview:tab];
    NSPoint windowPoint=NSMakePoint(80,190);
    NSPoint local=[stage convertPoint:windowPoint fromView:nil];
    NSPoint parent=[stage.superview convertPoint:windowPoint fromView:nil];
    printf("window=(%.0f,%.0f), parent=(%.0f,%.0f), stage=(%.0f,%.0f)\n", windowPoint.x,windowPoint.y,parent.x,parent.y,local.x,local.y);
    BOOL p=[stage hitTest:parent]==tab;
    BOOL l=[stage hitTest:local]==tab;
    printf("hitTest parent -> tab? %d   hitTest local -> tab? %d   engine checks local? %d\n",p,l,NSPointInRect(local,tab.frame));
    assert(!w.isVisible && p && !l && NSPointInRect(local,tab.frame));
    [w close];
}}
```

</details>

## Keyboard focus

The **first responder** is the object that gets the first chance to handle many keyboard events. I created two views, A and B, focused A, then asked the window to move focus to B with `makeFirstResponder`. [[4]](#ref-4)

| What the views did | Return value | First responder |
| --- | --- | --- |
| A refused to give up focus | false | A |
| A gave up focus, B declined it | true | Window |
| A gave up focus, B accepted it | true | B |

The second row is why it’s worth checking `window.firstResponder` after the call. The method can return `true` even when B didn’t get focus. Inside our own view, we can track the focused pane by ID. That lets you start typing in the new pane while the focus ring is still moving. [[4]](#ref-4)

<details>
<summary>Objective-C example for keyboard focus</summary>

The test checks the window’s first responder directly. It doesn’t simulate keystrokes.

```objective-c
#import <AppKit/AppKit.h>
#include <assert.h>
@interface Tile : NSView
@property BOOL keepFocus, refuseFocus;
@end
@implementation Tile
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)resignFirstResponder { return self.keepFocus ? NO : [super resignFirstResponder]; }
- (BOOL)becomeFirstResponder { return self.refuseFocus ? NO : [super becomeFirstResponder]; }
@end
int main(){@autoreleasepool {
   [NSApplication sharedApplication];
   NSWindow *w=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,400,100) styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
   w.releasedWhenClosed=NO;
   Tile *a=[[Tile alloc] initWithFrame:NSMakeRect(0,0,200,100)];
   Tile *b=[[Tile alloc] initWithFrame:NSMakeRect(200,0,200,100)];
   [w.contentView addSubview:a]; [w.contentView addSubview:b];
   assert(!w.isVisible && [a acceptsFirstResponder] && [b acceptsFirstResponder]);
   for (int i=0;i<3;i++) {
      assert([w makeFirstResponder:a]); assert(w.firstResponder == a);
      a.keepFocus = i==0; b.refuseFocus = i==1;
      BOOL switched=[w makeFirstResponder:b];
      printf("A veto=%d  B refuses=%d  result=%d  first responder=%s\n",a.keepFocus,b.refuseFocus,switched,w.firstResponder==a?"A":w.firstResponder==b?"B":w.firstResponder==w?"window":"other");
      assert(!w.isVisible && switched==(i!=0) && w.firstResponder==(i==0?(NSResponder*)a:i==1?(NSResponder*)w:(NSResponder*)b));
      a.keepFocus = NO;
   }
   [w close];
}}
```

</details>

## Text input while a pane moves

When you type Japanese, you might enter `ji`, see `じ` and then choose `字`. The text can change several times before you confirm it. AppKit calls the temporary part **marked text**. If the app treats the first J as a shortcut, the input method may never see it. [[3]](#ref-3) [[5]](#ref-5)

I called the text editing methods on an `NSTextView` to see how the selection changes. AppKit counts positions in UTF-16 units, so the cursor after `A👩‍💻` starts at 6. [[5]](#ref-5)

| Action | Text in the view | Cursor position |
| --- | --- | --- |
| Start | A👩‍💻 | 6 |
| Type ji | A👩‍💻ji | 8 |
| Convert to hiragana | A👩‍💻じ | 7 |
| Choose the character | A👩‍💻字 | 7 |

If the pane moves while you’re choosing a character, the menu of suggestions needs to follow the cursor. In the test, moving the pane 70 points changed the cursor’s screen position from x = 51 to x = 121. Ghostty fixed a similar problem with the dictation indicator. [[6]](#ref-6) [[7]](#ref-7)

Moving a rectangle in Rust doesn’t move the AppKit view that contains it. We need to give the text input system and accessibility controls the new positions, and tell the input context when the character positions change. [[6]](#ref-6) [[8]](#ref-8)

<details>
<summary>Objective-C example for text input and accessibility</summary>

This calls the public text methods directly. It checks positions in a hidden window. A live Japanese input session and VoiceOver still need testing.

```objective-c
#import <AppKit/AppKit.h>
#include <assert.h>
void show(NSTextView *v, const char *msg) {
    NSRange m=v.markedRange, s=v.selectedRange;
    printf("%s: %s, UTF8 count=%lu UTF16 count=%lu, marked=%ld/%lu selection=%lu/%lu\n",msg,v.string.UTF8String,[v.string lengthOfBytesUsingEncoding:NSUTF8StringEncoding],v.string.length,m.location==NSNotFound?-1:(long)m.location,m.length,s.location,s.length);
}
int main(){@autoreleasepool {
    [NSApplication sharedApplication];
    NSWindow *w=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,440,120) styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    w.releasedWhenClosed=NO;
    NSTextView *v=[[NSTextView alloc] initWithFrame:NSMakeRect(10,5,300,100)];
    [w.contentView addSubview:v];
    assert(!w.isVisible);
    v.richText=NO; v.string=@"A👩‍💻"; [v setSelectedRange:NSMakeRange(v.string.length,0)];
    show(v,"start");
    [v setMarkedText:@"ji" selectedRange:NSMakeRange(2,0) replacementRange:NSMakeRange(NSNotFound,0)]; show(v,"mark");
    [v setMarkedText:@"じ" selectedRange:NSMakeRange(1,0) replacementRange:NSMakeRange(NSNotFound,0)]; show(v,"compose");
    [v insertText:@"字" replacementRange:NSMakeRange(NSNotFound,0)]; show(v,"commit");
    assert([v.string isEqualToString:@"A👩‍💻字"] && v.selectedRange.location==7 && !v.hasMarkedText);
    NSAccessibilityElement *button = [NSAccessibilityElement accessibilityElementWithRole:NSAccessibilityButtonRole frame:NSZeroRect label:@"Close" parent:v];
    button.accessibilityFrameInParentSpace=NSMakeRect(5,5,10,10);
    NSRect before=button.accessibilityFrame;
    NSRect ref=[v firstRectForCharacterRange:NSMakeRange(7,0) actualRange:NULL];
    [v setFrameOrigin:NSMakePoint(80,5)];
    [v.inputContext invalidateCharacterCoordinates];
    NSRect after=button.accessibilityFrame;
    NSRect ref2=[v firstRectForCharacterRange:NSMakeRange(7,0) actualRange:NULL];
    printf("view moved +70 pt. AX x %.1f to %.1f; caret x %.1f to %.1f\n",before.origin.x,after.origin.x,ref.origin.x,ref2.origin.x);
    assert(!w.isVisible);
    [w close];
}}
```

</details>

## AppKit, Core Animation and SwiftUI

AppKit manages its views on the main thread. With Core Animation, a layer can already hold the final position of a tab while the screen shows it halfway there. The layer’s `presentation()` copy gives an estimate of the current position. That’s useful if you grab the tab before it stops moving. [[1]](#ref-1) [[9]](#ref-9)

Starting with macOS 15, an AppKit app can also use SwiftUI animations. This example moves an `NSView` with a spring. It type-checked against the macOS 27.2 SDK. SwiftUI can calculate some intermediate values on a background thread inside the app. [[10]](#ref-10)

```swift
import AppKit
import SwiftUI

@MainActor @available(macOS 15.0, *)
func moveTab(_ tab: NSView, to x: CGFloat) {
    NSAnimationContext.animate(.spring(duration: 0.3)) {
        tab.frame.origin.x = x
    }
}
```

Our Rust spring already calculates the position for each frame. When we apply that position to a native layer, we should disable its automatic animation. Otherwise every frame starts another animation toward the position Rust just calculated. [[9]](#ref-9)

## When the display shows a frame

A display link calls the app when it’s time to prepare another frame. On macOS 14 and later, an AppKit view can follow the display it’s on and stop getting callbacks while hidden. Metal’s display link also provides the surface to draw into. [[11]](#ref-11)

| Time | What it means |
| --- | --- |
| targetTimestamp | When Metal needs the request to present the frame. |
| targetPresentationTimestamp | When Metal expects the image to appear. |
| presentedTime | When the image actually appeared. |

`presentedTime` can be zero if you read it too early or the display dropped the frame. A separate issue is waiting for a surface to draw into. In a GPUI report, using the surface supplied by the display link brought the app from 30 to 60 fps on that Mac. [[12]](#ref-12) [[13]](#ref-13)

If a thumbnail finishes loading while the app is drawing its last frame, somebody still has to request one more frame. GPUI keeps requests that arrive during the callback so the image can appear without waiting for you to move the mouse. [[13]](#ref-13)

## Pros and cons

- AppKit lets us use the Mac’s windows, keyboard handling and text input while drawing our own controls in Rust.
- For every custom control, we have to supply the behavior AppKit normally gets from a native view. That includes focus, keyboard navigation, accessibility actions and the control’s position on screen.

## References

<a name="ref-1"></a>**[1] Apple.** [Cocoa Event Handling Guide](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/EventOverview/EventArchitecture/EventArchitecture.html) · [Handling mouse events](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/EventOverview/HandlingMouseEvents/HandlingMouseEvents.html) · [NSView](https://developer.apple.com/documentation/appkit/nsview). Compared with the public macOS 27.2 SDK headers.

<a name="ref-2"></a>**[2] Apple.** [NSView.hitTest(_:)](https://developer.apple.com/documentation/appkit/nsview/hittest%28_:%29) · [Event timestamps](https://developer.apple.com/documentation/appkit/nsevent/timestamp) · [Mouse coalescing](https://developer.apple.com/documentation/appkit/nsevent/ismousecoalescingenabled)

<a name="ref-3"></a>**[3] Zed Industries.** [Native mouse translation](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/events.rs#L298-L328) · [GPUI mouse fields](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/interactive.rs#L492-L503) · [Key equivalents](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/window.rs#L2841-L2921) · [Input method routing](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/window.rs#L3572-L3685). Zed 610ea4b.

<a name="ref-4"></a>**[4] Apple.** [NSWindow.makeFirstResponder(_:)](https://developer.apple.com/documentation/appkit/nswindow/makefirstresponder%28_:%29) · [Field editors](https://developer.apple.com/documentation/appkit/nswindow/fieldeditor%28_:for:%29)

<a name="ref-5"></a>**[5] Apple.** [NSString.length](https://developer.apple.com/documentation/foundation/nsstring/length) · [NSTextInputClient](https://developer.apple.com/documentation/appkit/nstextinputclient) · [Replacing marked text](https://developer.apple.com/documentation/appkit/nstextinputclient/setmarkedtext%28_:selectedrange:replacementrange:%29)

<a name="ref-6"></a>**[6] Apple.** [Candidate rectangle in screen space](https://developer.apple.com/documentation/appkit/nstextinputclient/firstrect%28forcharacterrange:actualrange:%29) · [Invalidating character coordinates](https://developer.apple.com/documentation/appkit/nstextinputcontext/invalidatecharactercoordinates%28%29)

<a name="ref-7"></a>**[7] Ghostty contributors.** [Misplaced dictation indicator, issue 8493](https://github.com/ghostty-org/ghostty/issues/8493) · [AppKit coordinate conversion at 3ffe84d](https://github.com/ghostty-org/ghostty/blob/3ffe84dc137d70eb7dce7d5a22ed7a5e85f2e480/macos/Sources/Ghostty/Surface%20View/SurfaceView_AppKit.swift#L2044-L2099)

<a name="ref-8"></a>**[8] Apple.** [Implementing accessibility for custom controls](https://developer.apple.com/library/archive/documentation/Accessibility/Conceptual/AccessibilityMacOSX/ImplementingAccessibilityforCustomControls.html) · [NSAccessibilityElement](https://developer.apple.com/documentation/appkit/nsaccessibilityelement-swift.class)

<a name="ref-9"></a>**[9] Apple.** [Implicit animations](https://developer.apple.com/documentation/appkit/nsanimationcontext/allowsimplicitanimation) · [Core Animation model and presentation](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/CoreAnimationBasics/CoreAnimationBasics.html) · [Presentation copy](https://developer.apple.com/documentation/quartzcore/calayer/presentation%28%29) · [Disabling layer actions](https://developer.apple.com/documentation/quartzcore/catransaction/setdisableactions%28_:%29)

<a name="ref-10"></a>**[10] Apple.** [Unifying your app’s animations](https://developer.apple.com/documentation/swiftui/unifying-your-app-s-animations) · [NSAnimationContext.animate](https://developer.apple.com/documentation/appkit/nsanimationcontext/animate%28_:changes:completion:%29) · [What’s new in SwiftUI, WWDC24 at 18:34](https://developer.apple.com/videos/play/wwdc2024/10144/?time=1114) · [SwiftUI performance, WWDC25](https://developer.apple.com/videos/play/wwdc2025/266/)

<a name="ref-11"></a>**[11] Apple.** [NSView display link](https://developer.apple.com/documentation/appkit/nsview/displaylink%28target:selector:%29) · [CAMetalDisplayLink](https://developer.apple.com/documentation/quartzcore/cametaldisplaylink) · [Metal update callback](https://developer.apple.com/documentation/quartzcore/cametaldisplaylinkdelegate/metaldisplaylink%28_:needsupdate:%29)

<a name="ref-12"></a>**[12] Apple.** [Submission deadline](https://developer.apple.com/documentation/quartzcore/cametaldisplaylink/update/targettimestamp) · [Target presentation](https://developer.apple.com/documentation/quartzcore/cametaldisplaylink/update/targetpresentationtimestamp) · [MTLDrawable.presentedTime](https://developer.apple.com/documentation/metal/mtldrawable/presentedtime)

<a name="ref-13"></a>**[13] shreeve and Zed Industries.** [Fixing 30 fps animations on M5, PR 65472](https://github.com/zed-industries/zed/pull/65472) · [Drawable lifetime](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/window.rs#L3539-L3566) · [Pause and wake](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/display_link.rs#L297-L361) · [Later requests](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/display_link.rs#L616-L642). Implementation at 610ea4b.
