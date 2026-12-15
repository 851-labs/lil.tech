#import "access.h"

@interface LilAXChild : NSAccessibilityElement
@property LilAXItem item;
@end

@interface LilAccessibleView ()
@property (nonatomic, strong, readonly) LilAXChild *selectedRow;
@end

@implementation LilAXChild

- (BOOL)accessibilityNotifiesWhenDestroyed { return YES; }

- (NSRect)accessibilityFrame {
    LilAccessibleView *view = self.accessibilityParent;
    NSRect rect = NSMakeRect(_item.x, _item.y, _item.width, _item.height);
    if (!view.window || NSIsEmptyRect(rect) || !isfinite(_item.x) || !isfinite(_item.y)
        || !isfinite(_item.width) || !isfinite(_item.height)) return NSZeroRect;
    rect = NSIntersectionRect(rect, view.bounds);
    return NSIsEmptyRect(rect) ? NSZeroRect : NSAccessibilityFrameInView(view, rect);
}

- (BOOL)isAccessibilitySelected {
    LilAccessibleView *view = self.accessibilityParent;
    return _item.kind == LilAXRow ? view.selectedRow == self : view.accessibilityValue == self;
}

- (id)accessibilityValue {
    if (_item.kind == LilAXText) return [super accessibilityValue];
    return (_item.kind == LilAXTab || _item.kind == LilAXRow) ? @(self.isAccessibilitySelected) : nil;
}

- (BOOL)isAccessibilityFocused {
    LilAccessibleView *view = self.accessibilityParent;
    return view.window.firstResponder == view && view.accessibilityFocusedUIElement == self;
}

- (BOOL)accessibilityPerformPress {
    if (!NSThread.isMainThread || _item.kind == LilAXText) return NO;
    LilAccessibleView *view = self.accessibilityParent;
    return [view activateAccessibilityItem:_item];
}

- (void)setAccessibilityFocused:(BOOL)focused {
    if (focused && _item.kind == LilAXPane && !self.isAccessibilityFocused)
        [self accessibilityPerformPress];
}

- (BOOL)isAccessibilitySelectorAllowed:(SEL)selector {
    if (selector == @selector(setAccessibilityFocused:)) return _item.kind == LilAXPane;
    if (selector == @selector(accessibilityPerformPress)) return self.accessibilityParent && _item.kind != LilAXText;
    return [super isAccessibilitySelectorAllowed:selector];
}

@end

// A tab and a pane can have the same numeric ID.
static NSNumber *accessibilityKey(uint32_t kind, uint32_t identifier) {
    return @(((uint64_t)kind << 32) | identifier);
}

@implementation LilAccessibleView {
    NSMutableDictionary<NSNumber *, LilAXChild *> *_elements;
    NSArray<LilAXChild *> *_children;
    LilAXChild *_selected, *_focused;
    BOOL _options;
}

- (BOOL)isFlipped { return YES; }
- (BOOL)isAccessibilityElement { return YES; }
- (BOOL)isAccessibilityEnabled { return YES; }
- (NSAccessibilityRole)accessibilityRole {
    return _options ? NSAccessibilityGroupRole : NSAccessibilityTabGroupRole;
}
- (NSArray *)accessibilityChildren { return _children ?: @[]; }
- (id)accessibilityValue { return _selected; }
- (NSArray *)accessibilitySelectedChildren { return _selected ? @[_selected] : @[]; }
- (id)accessibilityFocusedUIElement { return _focused ?: self; }
- (BOOL)isAccessibilityFocused { return !_focused && [super isAccessibilityFocused]; }
- (BOOL)activateAccessibilityItem:(LilAXItem)item { return NO; }

- (id)accessibilityHitTest:(NSPoint)point {
    if (_selected && NSPointInRect(point, _selected.accessibilityFrame)) return _selected;
    for (LilAXChild *child in _children.reverseObjectEnumerator)
        if (NSPointInRect(point, child.accessibilityFrame)) return child;
    return self;
}

- (LilAXChild *)newChild:(LilAXItem)item {
    BOOL tab = item.kind == LilAXTab;
    LilAXChild *child = [LilAXChild new];
    child.accessibilityParent = self;
    child.accessibilityWindow = self.window;
    child.accessibilityTopLevelUIElement = self.window;
    child.accessibilityEnabled = YES;
    if (item.kind >= LilAXOption) {
        NSString *name;
        switch (item.kind) {
            case LilAXRow: name = @"row"; child.accessibilityRole = NSAccessibilityRadioButtonRole; break;
            case LilAXText: name = @"text"; child.accessibilityRole = NSAccessibilityStaticTextRole; break;
            case LilAXOption: name = @"option"; child.accessibilityRole = NSAccessibilityButtonRole; break;
            default: name = @"button"; child.accessibilityRole = NSAccessibilityButtonRole; break;
        }
        child.accessibilityIdentifier = [NSString stringWithFormat:@"lil.%@.%u", name, item.id];
        return child;
    }
    child.accessibilityRole = tab ? NSAccessibilityRadioButtonRole : NSAccessibilityGroupRole;
    if (tab) child.accessibilitySubrole = NSAccessibilityTabButtonSubrole;
    child.accessibilityLabel = [NSString stringWithFormat:@"%@ %u", tab ? @"Tab" : @"Pane", item.id];
    child.accessibilityIdentifier = [NSString stringWithFormat:@"lil.%@.%u", tab ? @"tab" : @"pane", item.id];
    return child;
}

- (void)updateAccessibility:(const LilAXItem *)items count:(size_t)count
                  activeTab:(uint32_t)tab focusedPane:(uint32_t)pane {
    [self updateAccessibility:items count:count labels:NULL selected:tab
                  focusedPane:pane selectedRow:0 modal:NO];
}

- (void)updateAccessibility:(const LilAXItem *)items count:(size_t)count
                     labels:(const char *const *)labels selected:(uint32_t)selected
                focusedPane:(uint32_t)pane selectedRow:(uint32_t)row modal:(BOOL)modal {
    if (!items && count) return;
    // A spring moving a rectangle doesn't change the tree or its observers.
    BOOL changed = _children.count != count || _options != modal;
    _options = modal;
    for (size_t i = 0; !changed && i < count; i++) {
        LilAXChild *child = _children[i];
        changed = child.item.kind != items[i].kind || child.item.id != items[i].id;
        if (!changed) child.item = items[i];
    }
    NSMutableDictionary<NSNumber *, LilAXChild *> *removed = _elements;
    if (changed) {
        _elements = [NSMutableDictionary dictionary];
        NSMutableArray *tabs = [NSMutableArray array], *panes = [NSMutableArray array];
        for (size_t i = 0; i < count; i++) {
            LilAXItem item = items[i];
            if (item.kind < LilAXTab || item.kind > LilAXText || (item.kind == LilAXOption) != modal) continue;
            if (item.kind >= LilAXOption && (!labels || !labels[i])) continue;
            NSNumber *name = accessibilityKey(item.kind, item.id);
            if (_elements[name]) continue;
            LilAXChild *child = removed[name] ?: [self newChild:item];
            [removed removeObjectForKey:name];
            child.item = item;
            if (item.kind == LilAXText) child.accessibilityValue = @(labels[i]);
            else if (item.kind >= LilAXOption) child.accessibilityLabel = @(labels[i]);
            _elements[name] = child;
            [(item.kind == LilAXTab ? tabs : panes) addObject:child];
        }
        self.accessibilityTabs = tabs;
        self.accessibilityContents = panes;
        NSArray *next = [tabs arrayByAddingObjectsFromArray:panes];
        changed = ![next isEqualToArray:_children];
        _children = next;
    }

    LilAXChild *oldSelected = _selected, *oldPane = _focused, *oldRow = _selectedRow;
    _selected = _elements[accessibilityKey(_options ? LilAXOption : LilAXTab, selected)];
    _focused = _elements[accessibilityKey(LilAXPane, pane)];
    _selectedRow = row ? _elements[accessibilityKey(LilAXRow, row)] : nil;
    if (changed) {
        for (LilAXChild *child in removed.objectEnumerator) {
            child.accessibilityParent = nil;
            child.accessibilityWindow = nil;
            child.accessibilityTopLevelUIElement = nil;
            child.accessibilityEnabled = NO;
            if (child.item.kind == LilAXText) child.accessibilityValue = nil;
            if (child.item.kind >= LilAXOption) child.accessibilityLabel = nil;
            NSAccessibilityPostNotification(child, NSAccessibilityUIElementDestroyedNotification);
            child.accessibilityElement = NO;
        }
        NSAccessibilityPostNotificationWithUserInfo(self, NSAccessibilityLayoutChangedNotification,
            @{NSAccessibilityUIElementsKey: _children});
    }
    if (_selectedRow != oldRow) {
        if (oldRow.accessibilityParent)
            NSAccessibilityPostNotification(oldRow, NSAccessibilityValueChangedNotification);
        if (_selectedRow) NSAccessibilityPostNotification(_selectedRow, NSAccessibilityValueChangedNotification);
    }
    if (_selected != oldSelected) {
        if (oldSelected.accessibilityParent)
            NSAccessibilityPostNotification(oldSelected, NSAccessibilityValueChangedNotification);
        if (_selected) NSAccessibilityPostNotification(_selected, NSAccessibilityValueChangedNotification);
        NSAccessibilityPostNotification(self, NSAccessibilityValueChangedNotification);
        if (_options) NSAccessibilityPostNotification(self, NSAccessibilitySelectedChildrenChangedNotification);
    }
    if (_focused && _focused != oldPane && self.window.keyWindow && self.window.firstResponder == self)
        NSAccessibilityPostNotification(_focused, NSAccessibilityFocusedUIElementChangedNotification);
}

@end
