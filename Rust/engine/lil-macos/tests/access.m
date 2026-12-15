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

static void standalone(TestView *view) {
    LilAXItem controls[] = {
        {LilAXText, 1, 20, 12, 300, 24},
        {LilAXToggle, 2, 20, 48, 300, 30},
        {LilAXButton | LilAXDisabled, UINT32_MAX, 20, 84, 140, 30},
        {LilAXButton, 4, 170, 84, 140, 30},
    };
    char heading[] = "Settings 1";
    const char *labels[] = {heading, "Show previews", "Apply", "Cancel"};
    [view updateViewAccessibility:controls count:4 labels:labels focused:2];
    NSArray *children = view.accessibilityChildren;
    assert([view.accessibilityRole isEqual:NSAccessibilityGroupRole] && !view.accessibilityTabs.count);
    assert(children.count == 4 && [view.accessibilityChildrenInNavigationOrder isEqual:children]);
    assert(!view.accessibilityValue && !view.accessibilitySelectedChildren.count);
    NSAccessibilityElement *title = children[0], *toggle = children[1];
    NSAccessibilityElement *apply = children[2], *cancel = children[3];
    assert([title.accessibilityRole isEqual:NSAccessibilityStaticTextRole]);
    assert([title.accessibilityValue isEqual:@"Settings 1"] && ![title accessibilityPerformPress]);
    assert([toggle.accessibilityRole isEqual:NSAccessibilityCheckBoxRole]);
    assert([toggle.accessibilitySubrole isEqual:NSAccessibilitySwitchSubrole]);
    assert([toggle.accessibilityValue isEqual:@NO] && !toggle.isAccessibilitySelected);
    assert(toggle.isAccessibilityFocused && view.accessibilityFocusedUIElement == toggle);
    assert([toggle accessibilityPerformPress] && view.pressed.kind == LilAXButton && view.pressed.id == 2);
    assert([toggle.accessibilityValue isEqual:@NO]); // The app owns the value.
    assert([apply.accessibilityRole isEqual:NSAccessibilityButtonRole]);
    assert(!apply.isAccessibilityEnabled && ![apply accessibilityPerformPress]);
    assert(![apply isAccessibilitySelectorAllowed:@selector(accessibilityPerformPress)]);
    assert([cancel accessibilityPerformPress] && view.pressed.id == 4);

    // Change captions, values, enabled state and focus without rebuilding.
    heading[9] = '2';
    assert([title.accessibilityValue isEqual:@"Settings 1"]);
    labels[2] = "Save";
    controls[1].kind |= LilAXChecked | LilAXDisabled;
    controls[2].kind = LilAXButton;
    controls[2].x += 3;
    [view updateViewAccessibility:controls count:4 labels:labels focused:UINT32_MAX];
    assert([view.accessibilityChildren isEqual:children] && [title.accessibilityValue isEqual:@"Settings 2"]);
    assert([toggle.accessibilityValue isEqual:@YES] && !toggle.isAccessibilityEnabled);
    assert(![toggle accessibilityPerformPress] && !toggle.isAccessibilityFocused);
    assert([apply.accessibilityLabel isEqual:@"Save"] && apply.isAccessibilityEnabled);
    assert(apply.isAccessibilityFocused && !apply.isAccessibilitySelected);
    assert([view accessibilityHitTest:apply.accessibilityFrame.origin] == apply);
    assert([apply accessibilityPerformPress] && view.pressed.id == UINT32_MAX);

    // Invalid, absent, text and disabled IDs never retarget keyboard focus.
    uint32_t noFocus[] = {0, 99, 1, 2};
    for (size_t i = 0; i < 4; i++) {
        [view updateViewAccessibility:controls count:4 labels:labels focused:noFocus[i]];
        assert(view.accessibilityFocusedUIElement == view && !apply.isAccessibilityFocused);
    }
    [view updateViewAccessibility:controls count:4 labels:labels focused:4];
    LilAXItem moved[] = {controls[2], controls[1], controls[0]};
    const char *movedLabels[] = {labels[2], labels[1], labels[0]};
    [view updateViewAccessibility:moved count:3 labels:movedLabels focused:4];
    assert(view.accessibilityChildren.firstObject == apply && view.accessibilityChildren.lastObject == title);
    assert(!cancel.accessibilityParent && ![cancel accessibilityPerformPress]);
    assert(view.accessibilityFocusedUIElement == view && !cancel.isAccessibilityFocused);

    // An ambiguous ID loses both entries, even across two different roles.
    LilAXItem invalid[] = {controls[2], {LilAXText, UINT32_MAX, 0, 0, 1, 1},
                           {LilAXButton, 0, 0, 0, 1, 1}, controls[0]};
    const char *invalidLabels[] = {"Save", "Count", "Zero", heading};
    [view updateViewAccessibility:invalid count:4 labels:invalidLabels focused:UINT32_MAX];
    assert(view.accessibilityChildren.count == 1 && view.accessibilityChildren[0] == title);
    assert(![apply accessibilityPerformPress] && view.accessibilityFocusedUIElement == view);
    [view updateViewAccessibility:controls count:4 labels:labels focused:UINT32_MAX];
    assert(view.accessibilityChildren[2] != apply && ![apply accessibilityPerformPress]);
    NSAccessibilityElement *save = view.accessibilityChildren[2];
    [view updateViewAccessibility:NULL count:0 labels:NULL focused:0];
    assert(!view.accessibilityChildren.count && ![save accessibilityPerformPress]);
    assert([view.accessibilityRole isEqual:NSAccessibilityGroupRole]);
}

static void choices(TestView *view) {
    LilAXItem choices[] = {
        {LilAXChoice | LilAXChecked, 10, 20, 40, 96, 28},
        {LilAXChoice, 11, 120, 40, 96, 28},
        {LilAXChoice | LilAXDisabled, 12, 220, 40, 96, 28},
    };
    const char *names[] = {"Compact", "Regular", "Large"};
    [view updateViewAccessibility:choices count:3 labels:names focused:11];
    NSArray *children = view.accessibilityChildren;
    assert(children.count == 3 && !view.accessibilityTabs.count);
    NSAccessibilityElement *small = children[0], *regular = children[1], *large = children[2];
    assert([small.accessibilityRole isEqual:NSAccessibilityRadioButtonRole]);
    assert(!small.accessibilitySubrole && [small.accessibilityIdentifier isEqual:@"lil.choice.10"]);
    assert([small.accessibilityLabel isEqual:@"Compact"] && [regular.accessibilityLabel isEqual:@"Regular"]);
    assert([small.accessibilityValue isEqual:@YES] && small.isAccessibilitySelected);
    assert([regular.accessibilityValue isEqual:@NO] && !regular.isAccessibilitySelected);
    assert(!small.isAccessibilityFocused && regular.isAccessibilityFocused);
    assert([regular accessibilityPerformPress] && view.pressed.kind == LilAXButton && view.pressed.id == 11);
    assert(!regular.isAccessibilitySelected); // Only the app changes selection.
    assert(!large.isAccessibilityEnabled && ![large accessibilityPerformPress]);
    assert(![large isAccessibilitySelectorAllowed:@selector(accessibilityPerformPress)]);

    choices[0].kind = LilAXChoice;
    choices[1].kind = LilAXChoice | LilAXChecked | LilAXDisabled;
    [view updateViewAccessibility:choices count:3 labels:names focused:11];
    assert([children isEqual:view.accessibilityChildren]);
    assert([small.accessibilityValue isEqual:@NO] && !small.isAccessibilitySelected);
    assert([regular.accessibilityValue isEqual:@YES] && regular.isAccessibilitySelected);
    assert(!regular.isAccessibilityFocused && ![regular accessibilityPerformPress]);
    assert(view.accessibilityFocusedUIElement == view);

    // Reusing an ID for a different role must retire the old action.
    choices[0].kind = LilAXButton;
    [view updateViewAccessibility:choices count:1 labels:names focused:10];
    assert(![small accessibilityPerformPress] && ![regular accessibilityPerformPress]);
    assert(!regular.isAccessibilitySelected && !regular.accessibilityValue);
    assert([view.accessibilityChildren.firstObject accessibilityPerformPress] && view.pressed.id == 10);
}

// A removed element clears its caption. Remember the last one exposed to observers.
@interface CaptionObserver : NSObject
@property(nonatomic, copy) NSString *last;
@end

@implementation CaptionObserver
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object
                       change:(NSDictionary *)change context:(void *)context {
    if ([object accessibilityLabel]) self.last = [object accessibilityLabel];
}
@end

static void scrolling(TestView *view) {
    LilAXItem rows[] = {
        {LilAXButton, 31, 12,  4, 190, 24},
        {LilAXChoice, 32, 12, 32, 190, 24},
        {LilAXToggle | LilAXChecked, 33, 12, 60, 190, 24},
    };
    const char *names[] = {"Previous", "First", "Show details"};
    [view updateViewAccessibility:rows count:3 labels:names focused:31];
    NSArray *before = view.accessibilityChildren;
    NSAccessibilityElement *gone = before[0], *choice = before[1], *toggle = before[2];
    CaptionObserver *caption = [CaptionObserver new];
    [choice addObserver:caption forKeyPath:@"accessibilityLabel" options:0 context:NULL];

    // Keep the visible row count constant while shifting the leading row out.
    LilAXItem next[] = {
        {LilAXChoice | LilAXChecked, 32, 12, -4, 190, 24},
        {LilAXToggle | LilAXDisabled, 33, 12, 24, 190, 24},
        {LilAXButton, 34, 12, 52, 190, 24},
    };
    const char *labels[] = {"Renamed", "Details", "Next"};
    [view updateViewAccessibility:next count:3 labels:labels focused:31];
    NSArray *visible = view.accessibilityChildrenInNavigationOrder;
    assert(visible.count == 3 && visible[0] == choice && visible[1] == toggle);
    assert(!gone.accessibilityParent && ![gone accessibilityPerformPress]);
    assert(view.accessibilityFocusedUIElement == view && !gone.isAccessibilityFocused);
    assert([caption.last isEqual:@"Renamed"] && choice.isAccessibilitySelected);
    assert([toggle.accessibilityLabel isEqual:@"Details"] && [toggle.accessibilityValue isEqual:@NO]);
    assert(!toggle.isAccessibilityEnabled && ![toggle accessibilityPerformPress]);
    NSRect clipped = NSMakeRect(12, NSHeight(view.bounds) - 20, 190, 20);
    assert(NSEqualRects(choice.accessibilityFrame, [view.window convertRectToScreen:clipped]));
    assert([view accessibilityHitTest:choice.accessibilityFrame.origin] == choice);
    [view updateViewAccessibility:next count:3 labels:labels focused:32];
    assert(choice.isAccessibilityFocused && [choice accessibilityPerformPress] && view.pressed.id == 32);

    // A duplicate later in the list invalidates even the first occurrence.
    // Observers must never receive a caption from either rejected row.
    next[2].id = 32;
    labels[0] = "Ambiguous";
    [view updateViewAccessibility:next count:3 labels:labels focused:32];
    [choice removeObserver:caption forKeyPath:@"accessibilityLabel"];
    assert([caption.last isEqual:@"Renamed"]);
    assert(view.accessibilityChildren.count == 1 && view.accessibilityChildren.firstObject == toggle);
    assert(![choice accessibilityPerformPress] && !choice.isAccessibilityFocused);
    assert(view.accessibilityFocusedUIElement == view);
}

static void fields(TestView *view) {
    LilAXItem items[] = {
        {LilAXButton, 31, 10, 10, 60, 28},
        {LilAXField, 32, 80, 10, 240, 28},
        {LilAXField, 33, 80, 48, 240, 28},
    };
    const char *labels[] = {"Back", "Search settings", "Find"};
    char query[] = "theme";
    const char *values[] = {NULL, query, ""};
    [view updateViewAccessibility:items count:3 labels:labels values:values focused:31];
    NSAccessibilityElement *search = view.accessibilityChildren[1];
    assert([search.accessibilityRole isEqual:NSAccessibilityTextFieldRole]);
    assert([search.accessibilityLabel isEqual:@"Search settings"] && !search.isAccessibilityFocused);
    assert([[view.accessibilityChildren[2] accessibilityValue] isEqual:@""]);
    query[0] = 'T';
    assert([search.accessibilityValue isEqual:@"theme"]);
    assert([search isAccessibilitySelectorAllowed:@selector(setAccessibilityFocused:)]);
    assert(![search isAccessibilitySelectorAllowed:@selector(setAccessibilityValue:)]);
    assert([search accessibilityPerformPress] && view.pressed.kind == LilAXButton && view.pressed.id == 32);
    [view updateViewAccessibility:items count:3 labels:labels values:values focused:31];
    assert(search == view.accessibilityChildren[1] && [search.accessibilityValue isEqual:@"Theme"]);
    assert([view.accessibilityChildren[0] accessibilityPerformPress] && view.pressed.id == 31);
    [search setAccessibilityFocused:YES];
    assert(view.pressed.id == 32);

    // Editing replaces the unfocused field. A retained object must lose its
    // value and the ability to request focus, even if the same ID reappears.
    [view updateViewAccessibility:items count:1 labels:labels focused:31];
    [view updateViewAccessibility:items count:3 labels:labels values:values focused:31];
    assert(search != view.accessibilityChildren[1] && !search.accessibilityValue && !search.accessibilityLabel);
    assert(![search accessibilityPerformPress]);
    assert(![search isAccessibilitySelectorAllowed:@selector(setAccessibilityFocused:)]);
    assert([view.accessibilityChildren[0] accessibilityPerformPress]);
    [search setAccessibilityFocused:YES];
    assert(view.pressed.id == 31);
}

int main(void) {
    @autoreleasepool {
        [NSApplication.sharedApplication setActivationPolicy:NSApplicationActivationPolicyProhibited];
        NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 80, 400, 300)
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        window.releasedWhenClosed = NO;
        TestView *view = [[TestView alloc] initWithFrame:window.contentView.bounds];
        window.contentView = view;
        assert([window makeFirstResponder:view] && !window.visible);
        standalone(view);
        choices(view);
        scrolling(view);
        fields(view);
        assert(!window.visible);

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
