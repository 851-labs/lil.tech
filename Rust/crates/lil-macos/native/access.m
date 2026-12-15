#import "access.h"

@interface LilAXChild : NSAccessibilityElement
@property LilAXItem item;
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
    return _item.kind == LilAXTab && [self.accessibilityParent accessibilityValue] == self;
}

- (id)accessibilityValue {
    return _item.kind == LilAXTab ? @(self.isAccessibilitySelected) : nil;
}

- (BOOL)isAccessibilityFocused {
    LilAccessibleView *view = self.accessibilityParent;
    return view.window.firstResponder == view && view.accessibilityFocusedUIElement == self;
}

- (BOOL)accessibilityPerformPress {
    if (!NSThread.isMainThread) return NO;
    LilAccessibleView *view = self.accessibilityParent;
    return [view activateAccessibilityItem:_item];
}

- (void)setAccessibilityFocused:(BOOL)focused {
    if (focused && _item.kind == LilAXPane && !self.isAccessibilityFocused)
        [self accessibilityPerformPress];
}

- (BOOL)isAccessibilitySelectorAllowed:(SEL)selector {
    if (selector == @selector(setAccessibilityFocused:)) return _item.kind == LilAXPane;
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
}

- (BOOL)isFlipped { return YES; }
- (BOOL)isAccessibilityElement { return YES; }
- (BOOL)isAccessibilityEnabled { return YES; }
- (NSAccessibilityRole)accessibilityRole { return NSAccessibilityTabGroupRole; }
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
    child.accessibilityRole = tab ? NSAccessibilityRadioButtonRole : NSAccessibilityGroupRole;
    if (tab) child.accessibilitySubrole = NSAccessibilityTabButtonSubrole;
    child.accessibilityLabel = [NSString stringWithFormat:@"%@ %u", tab ? @"Tab" : @"Pane", item.id];
    child.accessibilityIdentifier = [NSString stringWithFormat:@"lil.%@.%u", tab ? @"tab" : @"pane", item.id];
    child.accessibilityEnabled = YES;
    return child;
}

- (void)updateAccessibility:(const LilAXItem *)items count:(size_t)count
                  activeTab:(uint32_t)tab focusedPane:(uint32_t)pane {
    if (!items && count) return;
    // A spring moving a rectangle doesn't change the tree or its observers.
    BOOL changed = _children.count != count;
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
            if (item.kind != LilAXTab && item.kind != LilAXPane) continue;
            NSNumber *name = accessibilityKey(item.kind, item.id);
            if (_elements[name]) continue;
            LilAXChild *child = removed[name] ?: [self newChild:item];
            [removed removeObjectForKey:name];
            child.item = item;
            _elements[name] = child;
            [(item.kind == LilAXTab ? tabs : panes) addObject:child];
        }
        self.accessibilityTabs = tabs;
        self.accessibilityContents = panes;
        NSArray *next = [tabs arrayByAddingObjectsFromArray:panes];
        changed = ![next isEqualToArray:_children];
        _children = next;
    }

    LilAXChild *oldTab = _selected, *oldPane = _focused;
    _selected = _elements[accessibilityKey(LilAXTab, tab)];
    _focused = _elements[accessibilityKey(LilAXPane, pane)];
    if (changed) {
        for (LilAXChild *child in removed.objectEnumerator) {
            child.accessibilityParent = nil;
            child.accessibilityWindow = nil;
            child.accessibilityTopLevelUIElement = nil;
            child.accessibilityEnabled = NO;
            NSAccessibilityPostNotification(child, NSAccessibilityUIElementDestroyedNotification);
            child.accessibilityElement = NO;
        }
        NSAccessibilityPostNotificationWithUserInfo(self, NSAccessibilityLayoutChangedNotification,
            @{NSAccessibilityUIElementsKey: _children});
    }
    if (_selected != oldTab) {
        if (oldTab.accessibilityParent)
            NSAccessibilityPostNotification(oldTab, NSAccessibilityValueChangedNotification);
        if (_selected) NSAccessibilityPostNotification(_selected, NSAccessibilityValueChangedNotification);
        NSAccessibilityPostNotification(self, NSAccessibilityValueChangedNotification);
    }
    if (_focused && _focused != oldPane && self.window.keyWindow && self.window.firstResponder == self)
        NSAccessibilityPostNotification(_focused, NSAccessibilityFocusedUIElementChangedNotification);
}

@end
