// clang -fobjc-arc -Wall -Wextra -Werror -framework AppKit native/access.m tests/access.m -o access-test
#import "../native/access.h"
#include <assert.h>

@interface TestView : LilAccessibleView
@property LilAXItem pressed;
@end

@implementation TestView
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)activateAccessibilityItem:(LilAXItem)item {
    _pressed = item;
    return YES;
}
@end

int main(void) {
    @autoreleasepool {
        [NSApplication.sharedApplication setActivationPolicy:NSApplicationActivationPolicyProhibited];
        NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 80, 400, 300)
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        window.releasedWhenClosed = NO;
        TestView *view = [[TestView alloc] initWithFrame:window.contentView.bounds];
        window.contentView = view;
        assert([window makeFirstResponder:view] && !window.visible);

        LilAXItem items[] = {
            {LilAXTab, 7, 10, 4, 140, 24}, {LilAXTab, 9, 150, 4, 140, 24},
            {LilAXPane, 7, 8, 32, 190, 260}, {LilAXPane, 5, 202, 32, 190, 260},
        };
        [view updateAccessibility:items count:4 activeTab:7 focusedPane:5];
        assert([view.accessibilityRole isEqual:NSAccessibilityTabGroupRole]);
        assert([NSAccessibilityUnignoredChildren(view.accessibilityChildren) count] == 4);
        assert(view.accessibilityTabs.count == 2 && view.accessibilityContents.count == 2);
        NSAccessibilityElement *tab = view.accessibilityTabs[0], *other = view.accessibilityTabs[1];
        NSAccessibilityElement *pane = view.accessibilityContents[0], *focus = view.accessibilityContents[1];
        assert(tab.accessibilityParent == view && tab.accessibilityWindow == window);
        assert([tab.accessibilityRole isEqual:NSAccessibilityRadioButtonRole]);
        assert([tab.accessibilitySubrole isEqual:NSAccessibilityTabButtonSubrole]);
        assert([tab.accessibilityLabel isEqual:@"Tab 7"] && [pane.accessibilityLabel isEqual:@"Pane 7"]);
        assert([tab.accessibilityIdentifier isEqual:@"lil.tab.7"]);
        assert([pane.accessibilityIdentifier isEqual:@"lil.pane.7"]);
        assert(tab.isAccessibilitySelected && !other.isAccessibilitySelected);
        assert([tab.accessibilityValue boolValue] && view.accessibilityValue == tab);
        assert(focus.isAccessibilityFocused && view.accessibilityFocusedUIElement == focus);
        assert(!pane.isAccessibilityFocused && !view.isAccessibilityFocused);
        assert([other accessibilityPerformPress] && view.pressed.kind == LilAXTab && view.pressed.id == 9);
        pane.accessibilityFocused = YES;
        assert(view.pressed.kind == LilAXPane && view.pressed.id == 7);

        // Moving the window must change the screen frame without another snapshot.
        NSRect frame = [window convertRectToScreen:NSMakeRect(10, 300 - 4 - 24, 140, 24)];
        assert(NSEqualRects(tab.accessibilityFrame, frame));
        [window setFrameOrigin:NSMakePoint(180, 160)];
        assert(NSEqualRects(tab.accessibilityFrame, NSOffsetRect(frame, 80, 80)));
        assert([view accessibilityHitTest:tab.accessibilityFrame.origin] == tab);
        items[0].x = 15;
        [view updateAccessibility:items count:4 activeTab:9 focusedPane:7];
        assert(tab == view.accessibilityTabs.firstObject && !tab.isAccessibilitySelected);
        assert(other.isAccessibilitySelected && pane.isAccessibilityFocused && !focus.isAccessibilityFocused);
        assert(NSEqualRects(tab.accessibilityFrame, NSOffsetRect(frame, 85, 80)));

        // Reorder, repeat one ID and close a pane while retaining all old references.
        LilAXItem changed[] = {items[1], items[0], items[1], items[2]};
        [view updateAccessibility:changed count:4 activeTab:9 focusedPane:7];
        assert(view.accessibilityChildren.count == 3 && view.accessibilityContents.count == 1);
        assert(view.accessibilityTabs.firstObject == other && view.accessibilityTabs.lastObject == tab);
        assert(!focus.accessibilityParent && !focus.isAccessibilityElement && ![focus accessibilityPerformPress]);
        assert([tab accessibilityPerformPress] && view.pressed.kind == LilAXTab && view.pressed.id == 7);

        [view updateAccessibility:items + 1 count:2 activeTab:9 focusedPane:7];
        assert(!tab.accessibilityParent && ![tab accessibilityPerformPress]);
        assert(view.accessibilityChildrenInNavigationOrder.count == 2);
        assert(view.accessibilityTabs.firstObject == other && view.accessibilityContents.firstObject == pane);
        // Workspace and reader selections coexist, even with identical numeric IDs.
        LilAXItem inbox[] = {
            items[1], items[2],
            {LilAXRow, 7, 12, 36, 90, 28}, {LilAXRow, 4, 12, 68, 90, 28},
            {LilAXText, 7, 110, 36, 80, 126}, {LilAXButton, 256, 12, 168, 90, 28},
        };
        const char *names[] = {NULL, NULL, "Ada", "Dani", "Hi,\n\nLunch?", "Reload"};
        [view updateAccessibility:inbox count:6 labels:names selected:9 focusedPane:7 selectedRow:7 modal:NO];
        assert(view.accessibilityTabs.firstObject == other && other.isAccessibilitySelected);
        assert(view.accessibilityContents.firstObject == pane && pane.isAccessibilityFocused);
        NSAccessibilityElement *ada = view.accessibilityChildren[2], *dani = view.accessibilityChildren[3];
        NSAccessibilityElement *body = view.accessibilityChildren[4], *reload = view.accessibilityChildren[5];
        assert([ada.accessibilityLabel isEqual:@"Ada"] && [ada.accessibilityValue boolValue]);
        assert(ada.isAccessibilitySelected && !dani.isAccessibilitySelected);
        assert([dani accessibilityPerformPress] && view.pressed.kind == LilAXRow && view.pressed.id == 4);
        assert([body.accessibilityRole isEqual:NSAccessibilityStaticTextRole]);
        assert([body.accessibilityValue isEqual:@"Hi,\n\nLunch?"] && ![body accessibilityPerformPress]);
        assert(![body isAccessibilitySelectorAllowed:@selector(accessibilityPerformPress)]);
        assert([reload accessibilityPerformPress] && view.pressed.kind == LilAXButton && view.pressed.id == 256);
        assert([view accessibilityHitTest:ada.accessibilityFrame.origin] == ada);
        [view updateAccessibility:inbox count:6 labels:names selected:9 focusedPane:7 selectedRow:4 modal:NO];
        assert(!ada.isAccessibilitySelected && dani.isAccessibilitySelected && other.isAccessibilitySelected);
        [view updateAccessibility:inbox count:3 labels:names selected:9 focusedPane:7 selectedRow:0 modal:NO];
        assert(ada == view.accessibilityChildren.lastObject && !ada.isAccessibilitySelected);
        assert(![dani accessibilityPerformPress] && ![reload accessibilityPerformPress]);
        assert(!body.accessibilityParent && !body.isAccessibilityElement && !body.accessibilityValue);
        LilAXItem rows[] = {{LilAXOption, 7, 20, 60, 240, 34}, {LilAXOption, 11, 20, 94, 240, 34}};
        const char *labels[] = {"new tab", "split pane down"};
        [view updateAccessibility:rows count:2 labels:labels selected:7 focusedPane:0 selectedRow:0 modal:YES];
        assert(![pane accessibilityPerformPress] && ![other accessibilityPerformPress]);
        assert(![ada accessibilityPerformPress]);
        assert([view.accessibilityRole isEqual:NSAccessibilityGroupRole]);
        assert(!view.accessibilityTabs.count && view.accessibilityChildren.count == 2);
        NSAccessibilityElement *first = view.accessibilityChildren[0], *second = view.accessibilityChildren[1];
        assert([second.accessibilityLabel isEqual:@"split pane down"]);
        assert([second.accessibilityRole isEqual:NSAccessibilityButtonRole]);
        assert(first.isAccessibilitySelected && !second.isAccessibilitySelected);
        rows[1].y = 60;
        [view updateAccessibility:rows+1 count:1 labels:labels+1 selected:11 focusedPane:0 selectedRow:0 modal:YES];
        assert(second == view.accessibilityChildren.firstObject && second.isAccessibilitySelected);
        assert([view accessibilityHitTest:second.accessibilityFrame.origin] == second);
        assert(![first accessibilityPerformPress] && [second accessibilityPerformPress]);
        assert(view.pressed.kind == LilAXOption && view.pressed.id == 11);
        [view updateAccessibility:rows count:0 labels:labels selected:0 focusedPane:0 selectedRow:0 modal:YES];
        assert(![second accessibilityPerformPress] && !view.accessibilityChildren.count);
        [view updateAccessibility:NULL count:0 activeTab:0 focusedPane:0];
        assert(!view.accessibilityChildren.count && !view.accessibilityValue);
        assert(!view.accessibilityTabs.count && !view.accessibilityContents.count);
        assert(![tab accessibilityPerformPress] && ![pane accessibilityPerformPress]);
        assert(!tab.accessibilityParent && !tab.accessibilityWindow && !tab.isAccessibilitySelected);
        assert(NSEqualRects(pane.accessibilityFrame, NSZeroRect) && !pane.isAccessibilityFocused);
        assert(!window.visible);
        [window close];

        __weak LilAccessibleView *weakView;
        __weak NSAccessibilityElement *weakTab;
        @autoreleasepool {
            LilAccessibleView *temporary = [LilAccessibleView new];
            [temporary updateAccessibility:items count:4 activeTab:7 focusedPane:5];
            weakView = temporary;
            weakTab = temporary.accessibilityTabs.firstObject;
        }
        assert(!weakView && !weakTab);
    }
}
