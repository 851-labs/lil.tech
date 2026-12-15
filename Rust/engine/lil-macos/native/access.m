#import "access.h"

typedef NS_ENUM(uint8_t, LilAXRoot) {
    LilAXWorkspace, LilAXOptions, LilAXStandalone,
};

static uint32_t viewKind(uint32_t kind) {
    return kind & ~(LilAXChecked | LilAXDisabled);
}

static BOOL hasCheckedValue(uint32_t kind) {
    return kind == LilAXToggle || kind == LilAXChoice;
}

@interface LilAXChild : NSAccessibilityElement
@property LilAXItem item;
@end

@interface LilAccessibleView ()
@property (nonatomic, strong, readonly) LilAXChild *selectedRow;
@end

@implementation LilAXChild

- (BOOL)accessibilityNotifiesWhenDestroyed { return YES; }

// State and captions can change without replacing a control or its observers.
- (void)updateViewItem:(LilAXItem)item label:(const char *)label field:(const char *)field {
    BOOL enabled = !(item.kind & LilAXDisabled);
    BOOL checked = (item.kind & LilAXChecked) != 0;
    item.kind = viewKind(item.kind);
    _item = item;
    if (self.isAccessibilityEnabled != enabled) self.accessibilityEnabled = enabled;
    id value = hasCheckedValue(item.kind) ? @(checked) : nil;
    if (item.kind == LilAXField) value = @(field ?: "");
    if (value && ![self.accessibilityValue isEqual:value]) {
        BOOL existing = self.accessibilityValue != nil;
        self.accessibilityValue = value;
        if (existing) NSAccessibilityPostNotification(self, NSAccessibilityValueChangedNotification);
    }
    BOOL text = item.kind == LilAXText;
    NSString *old = text ? self.accessibilityValue : self.accessibilityLabel;
    NSString *next = @(label);
    if ([old isEqualToString:next]) return;
    if (text) self.accessibilityValue = next;
    else self.accessibilityLabel = next;
    if (old) NSAccessibilityPostNotification(self, text ? NSAccessibilityValueChangedNotification
                                                       : NSAccessibilityTitleChangedNotification);
}

- (NSRect)accessibilityFrame {
    LilAccessibleView *view = self.accessibilityParent;
    NSRect rect = NSMakeRect(_item.x, _item.y, _item.width, _item.height);
    if (!view.window || NSIsEmptyRect(rect) || !isfinite(_item.x) || !isfinite(_item.y)
        || !isfinite(_item.width) || !isfinite(_item.height)) return NSZeroRect;
    rect = NSIntersectionRect(rect, view.bounds);
    return NSIsEmptyRect(rect) ? NSZeroRect : NSAccessibilityFrameInView(view, rect);
}

- (BOOL)isAccessibilitySelected {
    if (_item.kind == LilAXChoice) return [self.accessibilityValue boolValue];
    LilAccessibleView *view = self.accessibilityParent;
    return _item.kind == LilAXRow ? view.selectedRow == self : view.accessibilityValue == self;
}

- (id)accessibilityValue {
    if (_item.kind == LilAXText || _item.kind == LilAXField || hasCheckedValue(_item.kind))
        return [super accessibilityValue];
    return (_item.kind == LilAXTab || _item.kind == LilAXRow) ? @(self.isAccessibilitySelected) : nil;
}

- (BOOL)isAccessibilityFocused {
    LilAccessibleView *view = self.accessibilityParent;
    return view.window.firstResponder == view && view.accessibilityFocusedUIElement == self;
}

- (BOOL)accessibilityPerformPress {
    if (!NSThread.isMainThread || _item.kind == LilAXText || !self.isAccessibilityEnabled) return NO;
    LilAccessibleView *view = self.accessibilityParent;
    LilAXItem action = _item;
    if (hasCheckedValue(action.kind) || action.kind == LilAXField) action.kind = LilAXButton;
    return [view activateAccessibilityItem:action];
}

- (void)setAccessibilityFocused:(BOOL)focused {
    if (focused && (_item.kind == LilAXPane || _item.kind == LilAXField) && !self.isAccessibilityFocused)
        [self accessibilityPerformPress];
}

- (BOOL)isAccessibilitySelectorAllowed:(SEL)selector {
    if (selector == @selector(setAccessibilityFocused:))
        return _item.kind == LilAXPane || (_item.kind == LilAXField && self.isAccessibilityEnabled);
    if (selector == @selector(accessibilityPerformPress))
        return self.accessibilityParent && self.isAccessibilityEnabled && _item.kind != LilAXText;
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
    LilAXRoot _root;
}

- (BOOL)isFlipped { return YES; }
- (BOOL)isAccessibilityElement { return YES; }
- (BOOL)isAccessibilityEnabled { return YES; }
- (NSAccessibilityRole)accessibilityRole {
    return _root == LilAXWorkspace ? NSAccessibilityTabGroupRole : NSAccessibilityGroupRole;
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
            case LilAXToggle:
                name = @"toggle";
                child.accessibilityRole = NSAccessibilityCheckBoxRole;
                child.accessibilitySubrole = NSAccessibilitySwitchSubrole;
                break;
            case LilAXChoice:
            case LilAXRow:
                name = item.kind == LilAXChoice ? @"choice" : @"row";
                child.accessibilityRole = NSAccessibilityRadioButtonRole;
                break;
            case LilAXField: name = @"field"; child.accessibilityRole = NSAccessibilityTextFieldRole; break;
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
    [self updateAccessibility:items count:count labels:labels values:NULL selected:selected focused:pane
                  selectedRow:row root:modal ? LilAXOptions : LilAXWorkspace];
}

- (void)updateViewAccessibility:(const LilAXItem *)items count:(size_t)count
                         labels:(const char *const *)labels focused:(uint32_t)focused {
    [self updateViewAccessibility:items count:count labels:labels values:NULL focused:focused];
}

- (void)updateViewAccessibility:(const LilAXItem *)items count:(size_t)count
                         labels:(const char *const *)labels values:(const char *const *)values
                        focused:(uint32_t)focused {
    [self updateAccessibility:items count:count labels:labels values:values selected:0 focused:focused
                  selectedRow:0 root:LilAXStandalone];
}

- (void)updateAccessibility:(const LilAXItem *)items count:(size_t)count
                     labels:(const char *const *)labels values:(const char *const *)values
                   selected:(uint32_t)selected focused:(uint32_t)focused
                selectedRow:(uint32_t)row root:(LilAXRoot)root {
    if (!items && count) return;
    BOOL standalone = root == LilAXStandalone;
    BOOL modal = root == LilAXOptions;
    // A mode change must retire even equally numbered buttons from the old view.
    BOOL replacing = _root != root;
    BOOL changed = replacing || _children.count != count;
    _root = root;
    for (size_t i = 0; !changed && i < count; i++) {
        LilAXChild *child = _children[i];
        uint32_t kind = standalone ? viewKind(items[i].kind) : items[i].kind;
        changed = child.item.kind != kind || child.item.id != items[i].id;
        if (standalone && (!labels || !labels[i])) changed = YES;
        if (!changed && !standalone) child.item = items[i];
    }
    // A duplicate later in the list can invalidate an earlier ID. Check the
    // entire list before notifying observers of label or value changes.
    if (standalone && !changed) {
        for (size_t i = 0; i < count; i++)
            [_children[i] updateViewItem:items[i] label:labels[i] field:values ? values[i] : NULL];
    }
    NSMutableDictionary<NSNumber *, LilAXChild *> *removed = _elements;
    if (changed) {
        _elements = [NSMutableDictionary dictionary];
        NSMutableArray *tabs = [NSMutableArray array], *contents = [NSMutableArray array];
        NSCountedSet *ids = nil;
        if (standalone) {
            // Omit both occurrences. Keeping either could activate the wrong action.
            ids = [NSCountedSet setWithCapacity:count];
            for (size_t i = 0; i < count; i++) [ids addObject:@(items[i].id)];
        }
        for (size_t i = 0; i < count; i++) {
            LilAXItem item = items[i];
            if (standalone) {
                item.kind = viewKind(item.kind);
                if (item.kind != LilAXText && item.kind != LilAXButton && item.kind != LilAXField
                    && !hasCheckedValue(item.kind)) continue;
                if (!item.id || [ids countForObject:@(item.id)] != 1) continue;
            } else if (item.kind < LilAXTab || item.kind > LilAXText || (item.kind == LilAXOption) != modal) {
                continue;
            }
            if (item.kind >= LilAXOption && (!labels || !labels[i])) continue;
            NSNumber *name = accessibilityKey(item.kind, item.id);
            if (_elements[name]) continue;
            LilAXChild *child = replacing ? nil : removed[name];
            if (child) [removed removeObjectForKey:name];
            else child = [self newChild:item];
            if (standalone) {
                [child updateViewItem:items[i] label:labels[i] field:values ? values[i] : NULL];
            } else {
                child.item = item;
                if (item.kind == LilAXText) child.accessibilityValue = @(labels[i]);
                else if (item.kind >= LilAXOption) child.accessibilityLabel = @(labels[i]);
            }
            _elements[name] = child;
            [(item.kind == LilAXTab ? tabs : contents) addObject:child];
        }
        self.accessibilityTabs = tabs;
        self.accessibilityContents = contents;
        NSArray *next = [tabs arrayByAddingObjectsFromArray:contents];
        changed = replacing || ![next isEqualToArray:_children];
        _children = next;
    }

    LilAXChild *oldSelected = _selected, *oldFocus = _focused, *oldRow = _selectedRow;
    _selected = standalone ? nil : _elements[accessibilityKey(modal ? LilAXOption : LilAXTab, selected)];
    if (standalone) {
        _focused = _elements[accessibilityKey(LilAXButton, focused)] ?:
                   _elements[accessibilityKey(LilAXToggle, focused)] ?:
                   _elements[accessibilityKey(LilAXChoice, focused)] ?:
                   _elements[accessibilityKey(LilAXField, focused)];
        if (!_focused.isAccessibilityEnabled) _focused = nil;
    } else {
        _focused = _elements[accessibilityKey(LilAXPane, focused)];
    }
    _selectedRow = row ? _elements[accessibilityKey(LilAXRow, row)] : nil;
    if (changed) {
        for (LilAXChild *child in removed.objectEnumerator) {
            child.accessibilityParent = nil;
            child.accessibilityWindow = nil;
            child.accessibilityTopLevelUIElement = nil;
            child.accessibilityEnabled = NO;
            if (child.item.kind == LilAXText || child.item.kind == LilAXField || hasCheckedValue(child.item.kind))
                child.accessibilityValue = nil;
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
        if (modal) NSAccessibilityPostNotification(self, NSAccessibilitySelectedChildrenChangedNotification);
    }
    if ((_focused || standalone) && _focused != oldFocus &&
        self.window.keyWindow && self.window.firstResponder == self)
        NSAccessibilityPostNotification(_focused ?: self, NSAccessibilityFocusedUIElementChangedNotification);
}

@end
