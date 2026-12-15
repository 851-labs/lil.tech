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

static id child(NSWindow *w, NSString *identifier) {
    id result = nil;
    for (id view in w.contentView.accessibilityChildren) {
        if ([[view accessibilityIdentifier] isEqual:identifier]) {
            assert(!result);
            result = view;
        }
    }
    assert(result);
    return result;
}

static NSButton *button(NSWindow *w, NSInteger tag) {
    NSButton *b = child(w, [NSString stringWithFormat:@"lil.button.%ld", (long)tag]);
    assert([b isKindOfClass:NSButton.class] && b.window == w && b.tag == tag);
    return b;
}

static void activate(NSControl *control) {
    assert(control.enabled && control.target && control.action);
    assert([control sendAction:control.action to:control.target]);
}

static void press(NSWindow *w, NSInteger tag) {
    activate(button(w, tag));
}

// Ask for a menu at the row's actual bounds without displaying it.
static NSMenu *menuForRow(NSWindow *w, id row) {
    NSRect r = [row accessibilityFrame];
    NSPoint p = [w convertPointFromScreen:NSMakePoint(NSMidX(r), NSMidY(r))];
    NSEvent *event = [NSEvent mouseEventWithType:NSEventTypeRightMouseDown location:p
        modifierFlags:0 timestamp:0 windowNumber:w.windowNumber context:nil
        eventNumber:0 clickCount:1 pressure:0];
    NSMenu *menu = [w.contentView menuForEvent:event];
    assert(menu);
    return menu;
}

static void calculator(NSWindow *w) {
    NSButton *plus = child(w, @"lil.button.19");
    press(w, 16); // 1
    press(w, 17); // 2
    press(w, 19); // +
    assert(plus == child(w, @"lil.button.19"));
    press(w, 18); // 3
    press(w, 22); // =
    assert([[child(w, @"lil.text.2") accessibilityValue] isEqual:@"15"]);
    press(w, 4);  // AC
    assert([[child(w, @"lil.text.2") accessibilityValue] isEqual:@"0"]);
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
    id toggle = w.contentView.accessibilityFocusedUIElement;
    assert([toggle isKindOfClass:NSSwitch.class] && [toggle tag] == 4);
    assert([w.contentView handleKey:key(w, 48, @"\x19", NSEventModifierFlagShift)]);
    assert([editor(w).string isEqual:@"a"]);
}

static void wideSettings(NSWindow *w) {
    NSButton *back = button(w, 30), *forward = button(w, 31);
    assert(!back.enabled && !forward.enabled);
    assert([child(w, @"lil.choice.40") isAccessibilitySelected]);
    // Follow an actual General link. Each link shares its target with
    // a sidebar row, but the two have distinct accessibility identities.
    assert([child(w, @"lil.button.62") accessibilityPerformPress]);
    assert([child(w, @"lil.choice.42") isAccessibilitySelected]);
    assert(back.enabled && !forward.enabled);
    NSView *root = w.contentView.superview;
    NSPoint p = [back convertPoint:NSMakePoint(NSMidX(back.bounds), NSMidY(back.bounds)) toView:root.superview];
    NSView *hit = [root hitTest:p];
    assert(hit == back || [hit isDescendantOf:back]);
    activate(back);
    assert([child(w, @"lil.choice.40") isAccessibilitySelected]);
    assert(forward.enabled);
    activate(forward);
    assert([child(w, @"lil.choice.42") isAccessibilitySelected]);
    assert([w.contentView handleKey:key(w, 3, @"f", NSEventModifierFlagCommand)]);
    assert(editor(w).isFieldEditor);
    NSSegmentedControl *themes = child(w, @"lil.group.11");
    assert(themes.window == w && themes.target && themes.action);
    [editor(w) insertText:@"contrast" replacementRange:NSMakeRange(0, 0)];
    // Filtering must retire the old choices before Tab or a display frame.
    assert(!themes.window && !themes.target && !themes.action);
    assert([child(w, @"lil.toggle.20") isKindOfClass:NSSwitch.class]);
    [editor(w) interpretKeyEvents:@[key(w, 48, @"\t", 0)]];

    // An accessibility client can edit the search cell without asking for focus.
    NSSearchField *search = child(w, @"lil.field.1");
    NSSearchFieldCell *cell = (NSSearchFieldCell *)search.cell;
    assert(!search.currentEditor);
    [cell setAccessibilityValue:@"Pine"];
    assert(search.currentEditor == editor(w) && [editor(w).string isEqual:@"Pine"]);
    assert([child(w, @"lil.group.11") isKindOfClass:NSSegmentedControl.class]);
    [editor(w) interpretKeyEvents:@[key(w, 48, @"\t", 0)]];
    assert(!search.currentEditor);
    [cell setAccessibilitySelectedTextRange:NSMakeRange(0, 4)];
    [cell setAccessibilitySelectedText:@"contrast"];
    assert([editor(w).string isEqual:@"contrast"]);
    assert([child(w, @"lil.toggle.20") isKindOfClass:NSSwitch.class]);
    [editor(w) interpretKeyEvents:@[key(w, 48, @"\t", 0)]];
    assert(!search.currentEditor);
    [cell.cancelButtonCell performClick:search];
    assert(!search.stringValue.length && [child(w, @"lil.choice.42") isAccessibilitySelected]);
}

static void files(NSWindow *w) {
    // The default folder is generated in memory. Filtering hides its selection.
    NSButton *back = button(w, 2), *pin = button(w, 16), *open = button(w, 17);
    id original = child(w, @"lil.choice.100");
    assert(!back.enabled && pin.enabled && open.enabled && [original isAccessibilitySelected]);
    NSSearchField *search = child(w, @"lil.field.3");
    assert([search isKindOfClass:NSSearchField.class] && [w makeFirstResponder:search]);
    NSTextView *field = editor(w);
    assert(field.isFieldEditor && field == search.currentEditor);
    assert(w.contentView.accessibilityFocusedUIElement == search);
    [field insertText:@"Photography" replacementRange:NSMakeRange(0, 0)];
    [field interpretKeyEvents:@[key(w, 48, @"\t", 0)]];
    NSButton *reveal = button(w, 15);
    assert(reveal.enabled && !pin.enabled && !open.enabled);
    assert(![original accessibilityPerformPress] && !search.currentEditor);
    id match = child(w, @"lil.choice.102");
    assert(![match isAccessibilitySelected]);

    // Return selects the only match, retiring Reveal before another click.
    assert([w.contentView handleKey:key(w, 48, @"\x19", NSEventModifierFlagShift)]);
    assert(search.currentEditor == editor(w) && [editor(w).string isEqual:@"Photography"]);
    [editor(w) interpretKeyEvents:@[key(w, 36, @"\r", 0)]];
    assert([match isAccessibilitySelected] && w.contentView.accessibilityFocusedUIElement == match);
    assert(!reveal.window && !reveal.action && !reveal.target && pin.enabled && open.enabled);
    NSMenu *menu = menuForRow(w, match);
    assert([menu itemWithTag:16].enabled && [menu itemWithTag:17].enabled);
    activate(open);
    assert(back.enabled && !open.enabled && !search.stringValue.length);
    assert(![match accessibilityPerformPress]);
    // Both first rows offer Pin with the same tag, title and bounds.
    // An outstanding menu for the parent must not pin a file in the child.
    [menu performActionForItemAtIndex:[menu indexOfItemWithTag:16]];
    assert([pin.accessibilityLabel isEqual:@"Pin"]);
    activate(back);
    assert(!back.enabled && open.enabled && [search.stringValue isEqual:@"Photography"]);
    id restored = child(w, @"lil.choice.102");
    assert([restored isAccessibilitySelected]);
    menu = menuForRow(w, restored);
    [menu performActionForItemAtIndex:[menu indexOfItemWithTag:16]];
    assert([pin.accessibilityLabel isEqual:@"Unpin"]);
}

static void notes(NSWindow *w) {
    NSEventModifierFlags cmd = NSEventModifierFlagCommand;
    // The native Pin button takes focus without replacing the document.
    // A direct edit must reach the app before we switch notes on the same frame.
    NSTextView *body = editor(w);
    assert(!body.isFieldEditor);
    id first = child(w, @"lil.choice.103");
    NSButton *pin = button(w, 2);
    assert([first isAccessibilitySelected] && [pin.accessibilityLabel isEqual:@"Pin note"]);
    body.selectedRange = NSMakeRange(1, 3);
    activate(pin);
    assert(w.firstResponder == pin && w.contentView.accessibilityFocusedUIElement == pin);
    assert([pin.accessibilityLabel isEqual:@"Unpin note"] && [first isAccessibilitySelected]);
    assert(NSEqualRanges(body.selectedRange, NSMakeRange(1, 3)));
    [body setAccessibilityValue:@"A changed note"];
    assert(editor(w) == body);
    assert([w.contentView handleKey:key(w, 30, @"]", cmd)]);
    assert(!body.window && !body.delegate && ![first isAccessibilitySelected]);
    id second = child(w, @"lil.choice.105");
    assert([second isAccessibilitySelected]);
    assert(![menuForRow(w, first) itemWithTag:2] && [menuForRow(w, second) itemWithTag:2].enabled);
    assert([w.contentView handleKey:key(w, 33, @"[", cmd)]);
    assert([first isAccessibilitySelected] && [editor(w).string isEqual:@"A changed note"]);

    NSTextView *old = editor(w);
    assert([w.contentView handleKey:key(w, 45, @"n", cmd)]);
    [w sendEvent:key(w, 0, @"a", 0)];
    assert(editor(w) != old && [editor(w).string isEqual:@"a"]);

    // Leave and return, rebuilding the text view from the selected note.
    assert([w.contentView handleKey:key(w, 30, @"]", cmd)]);
    assert([w.contentView handleKey:key(w, 33, @"[", cmd)]);
    assert([editor(w).string isEqual:@"a"]);
}

static void playground(NSWindow *w) {
    NSSegmentedControl *presets = child(w, @"lil.group.15");
    NSButton *replay = button(w, 41), *pause = button(w, 42);
    assert([presets isKindOfClass:NSSegmentedControl.class] && presets.segmentCount == 3);
    assert(presets.selectedSegment == 2 && !pause.enabled);
    presets.selectedSegment = 0;
    activate(presets);
    assert(w.firstResponder == presets && w.contentView.accessibilityFocusedUIElement == presets);
    assert([[child(w, @"lil.text.22") accessibilityValue] isEqual:@"250 ms"]);
    // Right arrow belongs to the focused presets, ahead of the app shortcut.
    assert([w.contentView handleKey:key(w, 124, @"\uf703", 0)]);
    assert(presets.selectedSegment == 1);
    assert([[child(w, @"lil.text.22") accessibilityValue] isEqual:@"500 ms"]);
    assert([[child(w, @"lil.text.26") accessibilityValue] isEqual:@"0.70"]);
    press(w, 23);
    assert(presets.selectedSegment == -1);
    assert([[child(w, @"lil.text.22") accessibilityValue] isEqual:@"550 ms"]);
    press(w, 3); // Reset
    assert(presets.selectedSegment == 2 && !pause.enabled);

    // Respect the system preference. Only change this session's own switch.
    if (NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion) {
        assert([child(w, @"lil.text.44") accessibilityValue]);
    } else {
        NSSwitch *reduce = child(w, @"lil.toggle.43");
        assert([reduce isKindOfClass:NSSwitch.class] && reduce.state == NSControlStateValueOff);
        activate(replay);
        activate(pause);
        assert([pause.accessibilityLabel isEqual:@"Resume"]);
        activate(reduce);
        assert(reduce.state == NSControlStateValueOn);
        assert(w.firstResponder == reduce && w.contentView.accessibilityFocusedUIElement == reduce);
    }
    assert(!replay.enabled && !pause.enabled);
    press(w, 40); // Reverse with reduced motion must settle immediately.
    assert([[child(w, @"lil.text.10") accessibilityValue] isEqual:@"0.0%"]);
    assert([[child(w, @"lil.text.6") accessibilityValue] isEqual:@"0.0%"]);
}

static void showComponent(NSWindow *w, NSInteger tag) {
    id row = child(w, [NSString stringWithFormat:@"lil.choice.%ld", (long)tag]);
    assert([row accessibilityPerformPress] && [row isAccessibilitySelected]);
}

static void galleryMenus(NSWindow *w) {
    // Two menus in one specimen must resolve only their own actions.
    id left = child(w, @"lil.text.2100"), right = child(w, @"lil.text.2105");
    NSMenu *colors = menuForRow(w, left), *shapes = menuForRow(w, right);
    assert([colors itemWithTag:2102].enabled && ![colors itemWithTag:2108]);
    assert([shapes itemWithTag:2108].enabled && ![shapes itemWithTag:2102]);
    [colors performActionForItemAtIndex:[colors indexOfItemWithTag:2102]];
    assert([[child(w, @"lil.text.2101") accessibilityValue] isEqual:@"Red"]);
    assert([[child(w, @"lil.text.2106") accessibilityValue] isEqual:@"Shape"]);
    shapes = menuForRow(w, right);
    [shapes performActionForItemAtIndex:[shapes indexOfItemWithTag:2108]];
    assert([[child(w, @"lil.text.2106") accessibilityValue] isEqual:@"Square"]);
    assert([[child(w, @"lil.text.2101") accessibilityValue] isEqual:@"Red"]);

    // A menu saved before scrolling cannot act on a retired specimen.
    colors = menuForRow(w, left);
    press(w, 24);
    assert(![left accessibilityParent] && ![right accessibilityParent]);
    [colors performActionForItemAtIndex:[colors indexOfItemWithTag:2103]];
    NSMenu *menu = menuForRow(w, child(w, @"lil.text.2110"));
    NSMenu *first = [menu itemWithTitle:@"First"].submenu;
    NSMenu *second = [menu itemWithTitle:@"Second"].submenu;
    assert([first itemWithTitle:@"Select"].tag == 2112 && [second itemWithTitle:@"Select"].tag == 2113);
    [second performActionForItemAtIndex:[second indexOfItemWithTag:2113]];
    assert([[child(w, @"lil.text.2111") accessibilityValue] isEqual:@"Second"]);
    press(w, 23);
    assert([[child(w, @"lil.text.2101") accessibilityValue] isEqual:@"Red"]);
    assert([[child(w, @"lil.text.2106") accessibilityValue] isEqual:@"Square"]);

    NSMenu *jump = menuForRow(w, child(w, @"lil.text.25"));
    assert([jump itemWithTitle:@"Different menus per trigger"].state == NSControlStateValueOn);
    [jump performActionForItemAtIndex:[jump indexOfItemWithTitle:@"Basic actions"]];
    assert(!button(w, 23).enabled && [child(w, @"lil.text.163") accessibilityParent]);
    jump = menuForRow(w, child(w, @"lil.text.25"));
    assert([jump itemWithTitle:@"Basic actions"].state == NSControlStateValueOn);
    showComponent(w, 11);
    [jump performActionForItemAtIndex:[jump indexOfItemWithTitle:@"SF Symbols"]];
    assert(!button(w, 23).enabled && [child(w, @"lil.toggle.120") isKindOfClass:NSSwitch.class]);
}

static void findExample(NSWindow *w, NSSearchField *sidebar, NSString *name) {
    assert([w.contentView handleKey:key(w, 3, @"f", NSEventModifierFlagCommand)]);
    assert(sidebar.currentEditor == editor(w));
    [editor(w) insertText:name replacementRange:NSMakeRange(0, editor(w).string.length)];
    [editor(w) interpretKeyEvents:@[key(w, 36, @"\r", 0)]];
    assert(!sidebar.stringValue.length);
}

static void galleryChoiceControls(NSWindow *w, NSSearchField *sidebar) {
    // Switching pages keeps each example's state.
    showComponent(w, 11);
    NSSwitch *sender = child(w, @"lil.toggle.120");
    assert([sender isKindOfClass:NSSwitch.class] && sender.state == NSControlStateValueOff);
    activate(sender);
    assert(w.firstResponder == sender && sender.state == NSControlStateValueOn);
    findExample(w, sidebar, @"Clipped switch");
    assert(!sender.window);
    // The clipped fallback is still exposed and operable through accessibility.
    id clipped = child(w, @"lil.toggle.127");
    assert(![clipped isKindOfClass:NSSwitch.class] && ![[clipped accessibilityValue] boolValue]);
    assert([clipped accessibilityPerformPress]);
    assert([[child(w, @"lil.toggle.127") accessibilityValue] boolValue]);
    findExample(w, sidebar, @"Disabled off");
    NSSwitch *off = child(w, @"lil.toggle.128");
    assert(!off.enabled && off.state == NSControlStateValueOff);
    press(w, 24);
    NSSwitch *on = child(w, @"lil.toggle.129");
    assert(!on.enabled && on.state == NSControlStateValueOn);

    showComponent(w, 12);
    NSSegmentedControl *first = child(w, @"lil.group.140");
    assert([first isKindOfClass:NSSegmentedControl.class] && first.segmentCount == 3);
    first.selectedSegment = 2;
    activate(first);
    assert(w.firstResponder == first && first.selectedSegment == 2);
    NSSegmentedControl *optional = child(w, @"lil.group.143");
    assert(optional.selectedSegment == -1 && !button(w, 146).enabled);
    optional.selectedSegment = 1;
    activate(optional);
    assert(optional.selectedSegment == 1 && first.selectedSegment == 2);
    press(w, 146);
    assert(optional.selectedSegment == -1 && first.selectedSegment == 2);

    // Arrow keys skip unavailable choices in both directions.
    findExample(w, sidebar, @"Disabled first segment");
    NSSegmentedControl *leading = child(w, @"lil.group.1070");
    assert(leading.enabled && ![leading isEnabledForSegment:0] && leading.selectedSegment == 1);
    press(w, 24);
    NSSegmentedControl *middle = child(w, @"lil.group.1073");
    assert(middle.enabled && ![middle isEnabledForSegment:1] && middle.selectedSegment == 0);
    activate(middle);
    assert(w.firstResponder == middle);
    assert([w.contentView handleKey:key(w, 124, @"\uf703", 0)] && middle.selectedSegment == 2);
    assert([w.contentView handleKey:key(w, 123, @"\uf702", 0)] && middle.selectedSegment == 0);
    press(w, 24);
    NSSegmentedControl *selected = child(w, @"lil.group.1076");
    assert(selected.enabled && ![selected isEnabledForSegment:1] && selected.selectedSegment == 1);
    press(w, 24);
    NSSegmentedControl *disabled = child(w, @"lil.group.1079");
    assert(!disabled.enabled && disabled.selectedSegment == 1);
    for (NSInteger i = 0; i < 3; ++i) assert(![disabled isEnabledForSegment:i]);
}

static void uiPlayground(NSWindow *w) {
    NSSearchField *sidebar = child(w, @"lil.field.1");
    assert([sidebar isKindOfClass:NSSearchField.class] && [child(w, @"lil.choice.10") isAccessibilitySelected]);
    assert(!button(w, 23).enabled && button(w, 24).enabled);
    NSButton *push = button(w, 100);
    activate(push);
    assert([push.accessibilityLabel isEqual:@"Activated"]);
    press(w, 24); // Next case
    assert(!push.window && !push.target && !push.action);
    // Inactive windows can suppress the tint while retaining the native bezel color.
    assert([button(w, 101).bezelColor isEqual:NSColor.controlAccentColor]);
    NSEventModifierFlags jump = NSEventModifierFlagCommand | NSEventModifierFlagOption;
    assert([w.contentView handleKey:key(w, 125, @"\uf701", jump)]);
    assert(button(w, 102).image);
    press(w, 24);
    assert(!button(w, 103).enabled);
    assert([w.contentView handleKey:key(w, 126, @"\uf700", jump)]);
    assert(button(w, 102).image);

    galleryChoiceControls(w, sidebar);
    showComponent(w, 13);
    NSMenu *menu = menuForRow(w, child(w, @"lil.text.163"));
    assert([menu itemWithTag:160].enabled && ![menu itemWithTag:2002]);
    [menu performActionForItemAtIndex:[menu indexOfItemWithTag:160]];
    assert([[child(w, @"lil.text.164") accessibilityValue] isEqual:@"Red"]);
    menu = menuForRow(w, child(w, @"lil.text.2000"));
    assert([menu itemWithTag:2003].image && ![menu itemWithTag:160]);
    [menu performActionForItemAtIndex:[menu indexOfItemWithTag:2003]];
    assert([[child(w, @"lil.text.2001") accessibilityValue] isEqual:@"Star"]);
    assert([[child(w, @"lil.text.164") accessibilityValue] isEqual:@"Red"]);
    showComponent(w, 10);
    assert([button(w, 100).accessibilityLabel isEqual:@"Activated"]);
    press(w, 2);
    assert([button(w, 100).accessibilityLabel isEqual:@"Button"]);

    // The demo field must not filter the sidebar or lose its query on remount.
    showComponent(w, 16);
    NSSearchField *search = child(w, @"lil.field.300");
    assert([search isKindOfClass:NSSearchField.class] && search.currentEditor == editor(w));
    [editor(w) insertText:@"park" replacementRange:NSMakeRange(0, 0)];
    assert(search.currentEditor == editor(w) && !sidebar.stringValue.length);
    assert([[child(w, @"lil.text.305") accessibilityValue] isEqual:@"2 places"]);
    press(w, 24);
    NSSearchField *compact = child(w, @"lil.field.3001");
    assert(!search.window && !search.delegate && compact.currentEditor == editor(w));
    [editor(w) insertText:@"ui.field_styled" replacementRange:NSMakeRange(0, 0)];
    assert([[child(w, @"lil.text.308") accessibilityValue] isEqual:@"1 component"]);
    press(w, 23);
    assert([child(w, @"lil.field.300") currentEditor] == editor(w) && [editor(w).string isEqual:@"park"]);
    showComponent(w, 12);
    assert(!compact.window && !compact.delegate && [child(w, @"lil.group.140") selectedSegment] == 2);
    showComponent(w, 16);
    assert([[child(w, @"lil.field.300") stringValue] isEqual:@"park"]);

    // Find transfers focus from one search field to the other. Return must
    // put the next edit into the document, even before the first editor frame.
    findExample(w, sidebar, @"Text Editor");
    NSTextView *body = editor(w);
    assert(!body.isFieldEditor);
    NSString *sample = body.string.copy;
    [body setAccessibilityValue:@"A new entry"];
    showComponent(w, 10);
    assert(!body.window);
    showComponent(w, 17);
    body = editor(w);
    assert([body.string isEqual:@"A new entry"]);
    press(w, 2); // Reset is an undoable replacement in this document.
    assert(editor(w) == body && [body.string isEqual:sample]);
    assert([body.enclosingScrollView performKeyEquivalent:key(w, 6, @"z", NSEventModifierFlagCommand)]);
    assert([body.string isEqual:@"A new entry"]);
}

static void check(void) {
    static BOOL requestedSearch;
    for (NSWindow *w in NSApp.windows) {
        void (*run)(NSWindow *);
        if ([w.title isEqual:@"Calculator"]) run = calculator;
        else if ([w.title isEqual:@"Settings"]) run = NSWidth(w.contentView.bounds) < 620 ? settings : wideSettings;
        else if ([w.title isEqual:@"Files"]) run = files;
        else if ([w.title isEqual:@"Notes"]) run = notes;
        else if ([w.title isEqual:@"Spring playground"]) run = playground;
        else if ([w.title isEqual:@"UI Playground"])
            run = NSWidth(w.contentView.bounds) == 780 ? galleryMenus : uiPlayground;
        else continue;
        assert(!NSApp.active && !NSApp.keyWindow && w.ignoresMouseEvents && w.alphaValue == 0);
        if (!w.contentView.accessibilityChildren.count) break;
        if (run == settings && !requestedSearch) {
            requestedSearch = YES;
            NSSearchField *query = nil;
            NSSegmentedControl *themes = nil;
            NSUInteger switches = 0;
            for (NSControl *child in w.contentView.accessibilityChildren) {
                if ([child isKindOfClass:NSSearchField.class]) query = (NSSearchField *)child;
                if ([child isKindOfClass:NSSegmentedControl.class]) themes = (NSSegmentedControl *)child;
                if ([child isKindOfClass:NSSwitch.class]) ++switches;
            }
            assert(switches == 5 && themes.segmentCount == 3 && themes.selectedSegment == 0);
            assert([query.accessibilityLabel isEqual:@"Search settings"] && query.stringValue.length == 0);
            assert([w.contentView handleKey:key(w, 48, @"\t", 0)]);
            // The real search field remains mounted when editing begins.
            assert(query.currentEditor == w.firstResponder);
            break;
        }
        if ((run == settings || run == notes) && ![w.firstResponder isKindOfClass:NSTextView.class]) break;
        // No display frame may intervene between the command and typing.
        run(w);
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
