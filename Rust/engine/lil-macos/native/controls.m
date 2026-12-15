#import "controls.h"
#import "field.h"
#import <QuartzCore/CALayer.h>

@implementation LilViewport
- (BOOL)isFlipped { return YES; }
- (BOOL)isAccessibilityElement { return NO; }

- (instancetype)initWithFrame:(NSRect)frame {
    if ((self = [super initWithFrame:frame])) {
        self.autoresizesSubviews = NO;
        self.clipsToBounds = YES;
        self.wantsLayer = YES;
        self.layer.masksToBounds = YES;
    }
    return self;
}

- (void)applyClip:(NSRect)clip {
    // Children keep their full frames in window coordinates. Moving a
    // viewport edge never recenters or shrinks the child inside it.
    if (!NSEqualRects(self.frame, clip)) self.frame = clip;
    if (!NSEqualRects(self.bounds, clip)) self.bounds = clip;
}

- (NSView *)hitTest:(NSPoint)point {
    if (!NSPointInRect(point, self.frame)) return nil;
    NSView *hit = [super hitTest:point];
    return hit == self ? nil : hit;
}
@end

BOOL LilVisibleAtScreenPoint(NSView *view, NSPoint screen) {
    if (!view.window || view.hiddenOrHasHiddenAncestor) return NO;
    NSPoint p = [view.window convertPointFromScreen:screen];
    // AppKit lets an unclipped child draw shadows beyond its own bounds.
    NSRect visible = NSIntersectionRect(view.bounds, view.visibleRect);
    return NSMouseInRect([view convertPoint:p fromView:nil], visible, view.flipped);
}

// A search field stays mounted while it is unfocused so the placeholder,
// cancel button, selection and search menu all belong to the same field.
@interface LilSearchField : NSSearchField
@property (nonatomic, copy) void (^onFocus)(void);
@property (nonatomic, copy) NSString *committed;
@end

static BOOL windowHasMarkedText(NSWindow *window) {
    NSResponder *responder = window.firstResponder;
    return [responder isKindOfClass:NSTextView.class] && [(NSTextView *)responder hasMarkedText];
}

// When the editor is inactive, AppKit writes directly to the accessibility
// cell without sending the normal text-change delegate notification.
@interface LilSearchCell : NSSearchFieldCell
@end
@implementation LilSearchCell
- (LilSearchField *)editableField {
    LilSearchField *field = (LilSearchField *)self.controlView;
    if (windowHasMarkedText(field.window)) return nil;
    return field.enabled && field.target ? field : nil;
}
- (void)setAccessibilityValue:(id)value {
    LilSearchField *field = self.editableField;
    if (!field) return;
    [super setAccessibilityValue:value];
    if (!field.currentEditor) [field sendAction:field.action to:field.target];
}
- (void)setAccessibilitySelectedText:(NSString *)text {
    LilSearchField *field = self.editableField;
    if (!field) return;
    if (field.currentEditor) {
        [super setAccessibilitySelectedText:text];
    } else {
        NSRange range = self.accessibilitySelectedTextRange;
        NSString *value = field.stringValue;
        if (range.location > value.length || range.length > value.length - range.location) return;
        [self setAccessibilityValue:[value stringByReplacingCharactersInRange:range withString:text ?: @""]];
    }
}
@end

@implementation LilSearchField
+ (Class)cellClass { return LilSearchCell.class; }
- (BOOL)becomeFirstResponder {
    BOOL accepted = [super becomeFirstResponder];
    if (accepted) {
        ((NSTextView *)self.currentEditor).allowsUndo = YES;
        if (self.onFocus) self.onFocus();
    }
    return accepted;
}
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    return LilFieldKeyEquivalent(self, event) || [super performKeyEquivalent:event];
}
- (void)syncValue:(NSString *)value {
    NSTextView *editor = (NSTextView *)self.currentEditor;
    if (editor.hasMarkedText || ([self.committed isEqual:value] &&
        (editor || [self.stringValue isEqual:value]))) return;
    NSString *prior = self.committed;
    self.committed = value;
    if (!editor) self.stringValue = value;
    else if (!LilReplaceFieldText(editor, value)) self.committed = prior;
}
@end

// A symbol in a custom row must leave that row clickable.
@interface LilImageView : NSImageView
@end
@implementation LilImageView
- (NSView *)hitTest:(NSPoint)point { return nil; }
@end

// AppKit drops bezel tints outside the key window. Large keys can use those
// colors to convey state even when another window has focus. Keep AppKit's
// keyboard handling, tracking, title layout and accessibility.
@interface LilKeyButton : NSButton
@property (nonatomic) uint32_t tint;
@end
@implementation LilKeyButton
- (void)drawRect:(NSRect)dirtyRect {
    CGFloat radius = MIN(self.bounds.size.width, self.bounds.size.height) * 0.5;
    NSBezierPath *shape = [NSBezierPath bezierPathWithRoundedRect:self.bounds
        xRadius:radius yRadius:radius];
    // Applying alpha resolves the label color for the current appearance.
    // Do that at draw time so a mounted key follows light and dark mode.
    NSColor *color = (_tint & LilAccent) ? NSColor.selectedContentBackgroundColor :
                     (_tint & LilOrange) ? NSColor.systemOrangeColor :
                     [NSColor.labelColor colorWithAlphaComponent:(_tint & LilGray) ? 0.18 : 0.075];
    if (self.isHighlighted) color = [color blendedColorWithFraction:0.22 ofColor:NSColor.labelColor];
    [color setFill];
    [shape fill];
    [super drawRect:dirtyRect];
}
@end

// Glass is a background for a group of controls, never a hit target.
@interface LilMaterial : NSView
@end
@implementation LilMaterial
- (NSView *)hitTest:(NSPoint)point { return nil; }
- (BOOL)isAccessibilityElement { return NO; }
@end

static NSView *material(void) {
    LilMaterial *host = [[LilMaterial alloc] initWithFrame:NSZeroRect];
    NSView *effect;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) {
        NSGlassEffectView *glass = [[NSGlassEffectView alloc] initWithFrame:host.bounds];
        glass.cornerRadius = 22;
        effect = glass;
    } else
#endif
    {
        NSVisualEffectView *blur = [[NSVisualEffectView alloc] initWithFrame:host.bounds];
        blur.material = NSVisualEffectMaterialHUDWindow;
        blur.blendingMode = NSVisualEffectBlendingModeWithinWindow;
        blur.wantsLayer = YES;
        blur.layer.cornerRadius = 18;
        blur.layer.masksToBounds = YES;
        effect = blur;
    }
    effect.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [host addSubview:effect];
    return host;
}

static NSString *string(const char *p) {
    return p ? ([NSString stringWithUTF8String:p] ?: @"") : @"";
}

static NSRect bounds(LilControlSpec item) {
    return NSMakeRect(item.x, item.y, item.w, item.h);
}

// Hold only the model until a context click. Replacing a parent retires
// its children's actions even when their own labels and IDs are unchanged.
@interface LilMenuEntry : NSObject
@property (nonatomic) NSRect region;
@property (nonatomic) uint32_t ownerID, identifier, kind, flags, depth;
@property (nonatomic, copy) NSString *label, *symbol;
@property (nonatomic, strong) LilMenuEntry *parent;
@property (nonatomic, weak) NSMenuItem *item;
@end
@implementation LilMenuEntry
@end

// The Rust strings are borrowed only during update. Retain the presentation
// inputs AppKit cannot report back, such as an SF Symbol's original name.
@interface LilMount : NSObject
@property (nonatomic, strong) NSView *view;
@property (nonatomic, strong) LilViewport *viewport;
@property (nonatomic) uint32_t kind, flags;
@property (nonatomic) float size;
@property (nonatomic, copy) NSString *label, *symbol;
@property (nonatomic) NSInteger selection;
- (BOOL)matches:(const LilControlSpec *)items count:(NSInteger)count;
- (void)applySelection;
@end
@implementation LilMount
- (BOOL)matches:(const LilControlSpec *)items count:(NSInteger)count {
    if (_kind != items[0].kind) return NO;
    if (_kind != LilSegment) return YES;
    // A retained accessibility element for an old segment must never
    // activate a replacement that happens to occupy the same index.
    NSSegmentedControl *group = (NSSegmentedControl *)_view;
    if (group.segmentCount != count) return NO;
    for (NSInteger i = 0; i < count; ++i)
        if ([group tagForSegment:i] != items[i].id) return NO;
    return YES;
}

- (void)applySelection {
    // Compare the actual control value. Setting the state again when AppKit
    // has already started a native transition can interrupt its animation.
    if (_kind == LilSwitch) {
        NSSwitch *toggle = (NSSwitch *)_view;
        if (toggle.state != _selection) toggle.state = _selection;
    } else if (_kind == LilSegment) {
        NSSegmentedControl *group = (NSSegmentedControl *)_view;
        if (group.selectedSegment != _selection) group.selectedSegment = _selection;
    }
}
@end

// Keep the native bezel at its preferred height inside the layout slot.
static NSRect fitted(NSControl *control, NSRect slot) {
    CGFloat h = MIN(slot.size.height, control.intrinsicContentSize.height);
    if (h > 0) {
        slot.origin.y += floor((slot.size.height - h) * 0.5);
        slot.size.height = h;
    }
    return slot;
}

@interface LilControls () <NSSearchFieldDelegate>
@end

@implementation LilControls {
    __weak NSView *_host;
    NSMutableDictionary<NSNumber *, LilMount *> *_views;
    NSMutableArray<LilMenuEntry *> *_menu;
    NSArray<NSControl *> *_children;
    __weak NSControl *_focus;
    NSInteger _focusedSegment;
    BOOL _updating;
}

- (instancetype)initWithHost:(NSView *)host {
    if ((self = [super init])) {
        _host = host;
        _views = [NSMutableDictionary dictionary];
        _menu = [NSMutableArray array];
        _children = @[];
    }
    return self;
}

- (NSArray<NSControl *> *)children { return _children; }
- (NSControl *)focus { return _focus; }

- (LilSearchField *)composingField {
    for (NSControl *view in _children) {
        if ([view isKindOfClass:LilSearchField.class] && [(NSTextView *)view.currentEditor hasMarkedText])
            return (LilSearchField *)view;
    }
    return nil;
}

- (BOOL)composing { return self.composingField != nil; }

- (void)remove:(NSNumber *)key {
    LilMount *mount = _views[key];
    NSView *view = mount.view;
    if ([view isKindOfClass:LilSearchField.class]) {
        LilSearchField *field = (LilSearchField *)view;
        field.delegate = nil;
        field.onFocus = nil;
        if (field.currentEditor) [_host.window makeFirstResponder:_host];
    }
    if ([view isKindOfClass:NSControl.class]) {
        ((NSControl *)view).target = nil;
        ((NSControl *)view).action = NULL;
    }
    if (_host.window.firstResponder == view) [_host.window makeFirstResponder:_host];
    [view removeFromSuperview];
    [mount.viewport removeFromSuperview];
    [_views removeObjectForKey:key];
}

- (void)close {
    _updating = YES;
    for (NSNumber *key in _views.allKeys) [self remove:key];
    _children = @[];
    _focus = nil;
    [_menu removeAllObjects];
    _updating = NO;
}

- (void)press:(NSControl *)sender {
    NSNumber *key = @(sender.tag);
    LilMount *mount = _views[key];
    if (_updating || sender != mount.view) return;
    BOOL allowed = sender.enabled && !self.composing;
    uint32_t identifier = (uint32_t)sender.tag;
    if (mount.kind == LilSegment) {
        NSSegmentedControl *group = (NSSegmentedControl *)sender;
        NSInteger i = group.selectedSegment;
        if (i < 0 || i >= group.segmentCount || ![group isEnabledForSegment:i]) allowed = NO;
        else identifier = (uint32_t)[group tagForSegment:i];
    }
    if (allowed && self.activate && self.activate(identifier)) return;
    // AppKit changes the value before sending the action. A rejected click
    // may never schedule another frame, especially during IME composition.
    if (_views[key] == mount) [mount applySelection];
}

- (BOOL)moveSegment:(NSInteger)step {
    if (![_focus isKindOfClass:NSSegmentedControl.class] || !_focus.enabled || self.composing ||
        (step != -1 && step != 1)) return NO;
    NSSegmentedControl *group = (NSSegmentedControl *)_focus;
    // Tab can focus an enabled option without changing a disabled selection.
    NSInteger start = group.selectedSegment;
    if (start < 0 || ![group isEnabledForSegment:start]) start = _focusedSegment;
    for (NSInteger next = start + step; next >= 0 && next < group.segmentCount; next += step) {
        if (![group isEnabledForSegment:next]) continue;
        group.selectedSegment = next;
        [self press:group];
        break;
    }
    return YES;
}

- (void)choose:(NSMenuItem *)item {
    LilMenuEntry *entry = item.representedObject;
    if (!_updating && item.enabled && self.activate && !self.composing &&
        [_menu indexOfObjectIdenticalTo:entry] != NSNotFound && entry.item == item &&
        (entry.flags & LilEnabled))
        self.activate(entry.identifier);
}

- (LilMenuEntry *)updateMenuItem:(LilControlSpec)item atIndex:(NSUInteger)index
                         parent:(LilMenuEntry *)parent {
    NSRect region = NSIntersectionRect(bounds(item), _host.bounds);
    BOOL command = item.kind == LilContextItem || (item.kind >= LilMenuAction && item.kind <= LilMenuRadio);
    if (NSIsEmptyRect(region) || (command && !item.id)) return nil;
    if (parent) {
        if (parent.ownerID != item.group || !NSEqualRects(parent.region, region)) return nil;
        if (!(parent.flags & LilEnabled)) item.flags &= ~LilEnabled;
    }
    LilMenuEntry *entry = index < _menu.count ? _menu[index] : nil;
    NSString *label = string(item.label);
    NSString *symbol = string(item.symbol);
    if (entry.kind == item.kind && entry.identifier == item.id && entry.ownerID == item.group &&
        entry.parent == parent && entry.depth == item.depth && entry.flags == item.flags &&
        [entry.label isEqual:label] && [entry.symbol isEqual:symbol] && NSEqualRects(entry.region, region))
        return entry;
    entry = [LilMenuEntry new];
    entry.kind = item.kind;
    entry.identifier = item.id;
    entry.ownerID = item.group;
    entry.parent = parent;
    entry.depth = item.depth;
    entry.flags = item.flags;
    entry.region = region;
    entry.label = label;
    entry.symbol = symbol;
    _menu[index] = entry;
    return entry;
}

- (NSMenuItem *)menuItemForEntry:(LilMenuEntry *)entry {
    if (entry.kind == LilMenuSeparator) return NSMenuItem.separatorItem;
    if (entry.kind == LilMenuHeader) {
        if (@available(macOS 14.0, *)) return [NSMenuItem sectionHeaderWithTitle:entry.label];
    }
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:entry.label action:NULL keyEquivalent:@""];
    item.enabled = entry.kind != LilMenuHeader && (entry.flags & LilEnabled);
    if (entry.symbol.length) {
        item.image = [NSImage imageWithSystemSymbolName:entry.symbol accessibilityDescription:nil];
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 270000
        if (@available(macOS 27.0, *)) item.preferredImageVisibility = NSMenuItemImageVisibilityVisible;
#endif
    }
    if (entry.kind == LilMenuSubmenu) {
        item.submenu = [[NSMenu alloc] initWithTitle:entry.label];
        item.submenu.autoenablesItems = NO;
        return item;
    }
    if (entry.kind == LilMenuHeader) return item;
    item.tag = entry.identifier;
    item.target = self;
    item.action = @selector(choose:);
    item.representedObject = entry;
    if (entry.kind == LilMenuMixed) item.state = NSControlStateValueMixed;
    if (entry.kind == LilMenuCheck || entry.kind == LilMenuRadio)
        item.state = entry.flags & LilSelected ? NSControlStateValueOn : NSControlStateValueOff;
    if (entry.kind == LilMenuRadio) {
        NSImage *dot = [NSImage imageWithSystemSymbolName:@"circle.fill" accessibilityDescription:nil];
        item.onStateImage = [dot imageWithSymbolConfiguration:
            [NSImageSymbolConfiguration configurationWithPointSize:7 weight:NSFontWeightRegular]];
    }
    if (item.enabled && (entry.flags & LilDestructive))
        item.attributedTitle = [[NSAttributedString alloc] initWithString:entry.label
            attributes:@{NSForegroundColorAttributeName: NSColor.systemRedColor}];
    return item;
}

- (NSMenu *)menuAtPoint:(NSPoint)point {
    NSMenu *menu = [NSMenu new];
    menu.autoenablesItems = NO;
    for (LilMenuEntry *entry in _menu) {
        if (!NSMouseInRect(point, entry.region, _host.flipped)) continue;
        NSMenu *level = entry.parent ? entry.parent.item.submenu : menu;
        NSMenuItem *item = [self menuItemForEntry:entry];
        entry.item = item;
        [level addItem:item];
    }
    return menu.numberOfItems ? menu : nil;
}

- (void)controlTextDidChange:(NSNotification *)notification {
    [self searchChanged:notification.object];
}

// The cancel button also sends an action when the search has no field editor.
- (void)searchChanged:(LilSearchField *)field {
    if (_updating || !field.enabled || field != _views[@(field.tag)].view) return;
    NSTextView *editor = (NSTextView *)field.currentEditor;
    NSString *text = editor ? editor.string : field.stringValue;
    if (editor.hasMarkedText || [field.committed isEqual:text]) return;
    if (!editor && windowHasMarkedText(field.window)) {
        // The cancel button clears its cell before asking the host. Restore
        // the query if a different editor still owns a marked range.
        field.stringValue = field.committed;
        return;
    }
    field.committed = text;
    if (self.edit) self.edit((uint32_t)field.tag, LilFieldChanged, text);
}

- (BOOL)control:(NSControl *)control textShouldEndEditing:(NSText *)editor {
    return ![(NSTextView *)editor hasMarkedText];
}

- (BOOL)control:(NSControl *)control textView:(NSTextView *)editor
    doCommandBySelector:(SEL)command {
    if (_updating || editor.hasMarkedText) return NO;
    if (self.tab && (command == @selector(insertTab:) || command == @selector(insertBacktab:)))
        return self.tab(command == @selector(insertBacktab:));
    uint32_t kind;
    if (command == @selector(insertNewline:)) kind = LilFieldSubmit;
    else if (command == @selector(cancelOperation:)) kind = LilFieldCancel;
    else if (command == @selector(moveUp:)) kind = LilFieldUp;
    else if (command == @selector(moveDown:)) kind = LilFieldDown;
    else return NO;
    if (self.edit) self.edit((uint32_t)control.tag, kind, editor.string);
    return YES;
}

- (NSView *)create:(const LilControlSpec *)items count:(NSInteger)count {
    LilControlSpec item = items[0];
    if (item.kind == LilGlass) return material();
    NSControl *control;
    if (item.kind == LilSearch) {
        LilSearchField *search = [[LilSearchField alloc] initWithFrame:NSZeroRect];
        search.delegate = self;
        search.target = self;
        search.action = @selector(searchChanged:);
        search.sendsSearchStringImmediately = YES;
        __weak LilControls *weak = self;
        uint32_t identifier = item.id;
        search.onFocus = ^{
            LilControls *owner = weak;
            if (owner && !owner->_updating && owner.activate) owner.activate(identifier);
        };
        control = search;
    } else if (item.kind == LilSwitch) {
        control = [[NSSwitch alloc] initWithFrame:NSZeroRect];
    } else if (item.kind == LilImage) {
        LilImageView *image = [[LilImageView alloc] initWithFrame:NSZeroRect];
        image.imageScaling = NSImageScaleProportionallyUpOrDown;
        control = image;
        control.accessibilityElement = NO;
    } else if (item.kind == LilSegment) {
        NSSegmentedControl *segments = [[NSSegmentedControl alloc] initWithFrame:NSZeroRect];
        segments.trackingMode = NSSegmentSwitchTrackingSelectOne;
        segments.segmentStyle = NSSegmentStyleRounded;
        segments.segmentDistribution = NSSegmentDistributionFillEqually;
        segments.segmentCount = count;
        for (NSInteger i = 0; i < count; ++i) [segments setTag:items[i].id forSegment:i];
        control = segments;
    } else if (item.kind == LilFlexible) {
        LilKeyButton *button = [[LilKeyButton alloc] initWithFrame:NSZeroRect];
        button.bordered = NO;
        [button setButtonType:NSButtonTypeMomentaryPushIn];
        control = button;
    } else {
        NSButton *button = [NSButton buttonWithTitle:@"" target:self action:@selector(press:)];
        button.bezelStyle = NSBezelStylePush;
        if (item.kind == LilProminent) button.bezelColor = NSColor.controlAccentColor;
        if (item.kind == LilSymbol) {
            button.bezelStyle = NSBezelStyleToolbar;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
            if (@available(macOS 26.0, *)) button.bezelStyle = NSBezelStyleGlass;
#endif
        }
        control = button;
    }
    if (item.kind != LilSearch && item.kind != LilImage) {
        control.target = self;
        control.action = @selector(press:);
    }
    control.tag = item.id;
    NSString *role = item.kind == LilSwitch ? @"toggle" : item.kind == LilSegment ? @"group" :
                     item.kind == LilSearch ? @"field" : @"button";
    control.accessibilityIdentifier = [NSString stringWithFormat:@"lil.%@.%u", role, item.id];
    control.cell.accessibilityIdentifier = control.accessibilityIdentifier;
    return control;
}

- (void)configure:(LilMount *)mount item:(LilControlSpec)item {
    NSControl *control = (NSControl *)mount.view;
    NSString *label = string(item.label);
    NSString *symbol = string(item.symbol);
    BOOL first = !mount.label;
    BOOL relabel = ![mount.label isEqual:label];
    BOOL newSymbol = ![mount.symbol isEqual:symbol];
    BOOL selected = (item.flags & LilSelected) != 0;
    // LilImageView already ignores input. Disabling it also dims its tint.
    BOOL enabled = item.kind == LilImage || (item.flags & LilEnabled) != 0;
    if (control.enabled != enabled && !(item.kind == LilSearch &&
        [(NSTextView *)control.currentEditor hasMarkedText])) control.enabled = enabled;
    if (relabel) {
        mount.label = label;
        control.accessibilityLabel = label;
    }
    if (newSymbol) mount.symbol = symbol;
    NSRect frame = bounds(item);
    if (item.kind == LilSwitch) {
        NSSwitch *toggle = (NSSwitch *)control;
        mount.selection = selected ? NSControlStateValueOn : NSControlStateValueOff;
        [mount applySelection];
        frame = fitted(control, frame);
        CGFloat width = MIN(frame.size.width, toggle.intrinsicContentSize.width);
        frame.origin.x = NSMaxX(frame) - width;
        frame.size.width = width;
    } else if (item.kind == LilSearch) {
        LilSearchField *field = (LilSearchField *)control;
        if (relabel) {
            field.placeholderString = label;
            field.cell.accessibilityLabel = label;
        }
        [field syncValue:string(item.value)];
        frame = fitted(control, frame);
    } else if (item.kind == LilImage) {
        NSImageView *image = (NSImageView *)control;
        if (newSymbol)
            image.image = [NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil];
        if (first || ((item.flags ^ mount.flags) & LilSelected))
            image.contentTintColor = selected ? NSColor.controlAccentColor : NSColor.secondaryLabelColor;
    } else {
        NSButton *button = (NSButton *)control;
        if (relabel) button.title = label;
        if (item.kind == LilSymbol && (newSymbol || relabel)) {
            button.image = symbol.length ? [NSImage imageWithSystemSymbolName:symbol
                accessibilityDescription:label] : nil;
            button.imagePosition = button.image ? NSImageOnly : NSNoImage;
            button.toolTip = label;
        }
        if (item.kind == LilFlexible) {
            if (first || item.size != mount.size) {
                button.font = [NSFont monospacedDigitSystemFontOfSize:item.size weight:NSFontWeightMedium];
                mount.size = item.size;
            }
            if (first || ((item.flags ^ mount.flags) & (LilGray | LilOrange | LilAccent))) {
                LilKeyButton *key = (LilKeyButton *)button;
                key.tint = item.flags & (LilGray | LilOrange | LilAccent);
                key.contentTintColor = (item.flags & LilAccent) ? NSColor.alternateSelectedControlTextColor :
                                       (item.flags & LilOrange) ? NSColor.blackColor : NSColor.labelColor;
                key.needsDisplay = YES;
            }
        } else if (item.kind != LilSymbol) frame = fitted(button, frame);
    }
    mount.flags = item.flags;
    if ((!_deferPlacement || first) && !NSEqualRects(frame, control.frame)) {
        control.frame = frame;
        if (item.kind == LilSearch) [control.currentEditor.inputContext invalidateCharacterCoordinates];
    }
}

- (void)insert:(LilMount *)mount {
    // A resize or appearance change can add glass after controls are mounted.
    // Keep it above the Metal canvas and behind our other views.
    if (mount.kind == LilGlass) {
        for (NSView *sibling in _host.subviews) {
            if (![sibling isKindOfClass:LilViewport.class]) continue;
            NSView *content = sibling.subviews.firstObject;
            if ([content isKindOfClass:NSControl.class] && _views[@(content.tag)].view == content) {
                [_host addSubview:mount.viewport positioned:NSWindowBelow relativeTo:sibling];
                return;
            }
        }
    }
    [_host addSubview:mount.viewport];
}

- (void)update:(const LilControlSpec *)items count:(size_t)count focused:(uint32_t)focused {
    _updating = YES;
    // Disabling the first responder can make the window itself respond
    // before we finish updating. Remember whether the host should take over.
    BOOL hadFocus = _focus && (_host.window.firstResponder == _focus || _focus.currentEditor);
    LilSearchField *composing = self.composingField;
    NSMutableSet *keep = [NSMutableSet set];
    NSMutableArray<NSControl *> *children = [NSMutableArray array];
    NSUInteger menuCount = 0;
    LilMenuEntry *parent = nil;
    NSControl *focus = nil;
    NSInteger focusedSegment = -1;
    for (size_t i = 0; i < count; ++i) {
        LilControlSpec item = items[i];
        BOOL valid = isfinite(item.x) && isfinite(item.y) && isfinite(item.w) && isfinite(item.h) &&
                     item.w > 0 && item.h > 0;
        if (item.kind == LilContextItem || (item.kind >= LilMenuAction && item.kind <= LilMenuSubmenu)) {
            while (parent && parent.depth >= item.depth) parent = parent.parent;
            if (!valid || (item.depth && (!parent || parent.depth + 1 != item.depth))) continue;
            LilMenuEntry *entry = [self updateMenuItem:item atIndex:menuCount parent:parent];
            if (entry) {
                ++menuCount;
                if (item.kind == LilMenuSubmenu) parent = entry;
            }
            continue;
        }
        parent = nil;
        if (!valid || !item.id) continue;
        NSRect clip = _host.bounds;
        if (item.flags & LilHasClip) {
            NSRect region = NSMakeRect(item.clip[0], item.clip[1], item.clip[2], item.clip[3]);
            if (!isfinite(NSMinX(region)) || !isfinite(NSMinY(region)) ||
                !isfinite(NSMaxX(region)) || !isfinite(NSMaxY(region)) || NSIsEmptyRect(region)) continue;
            clip = NSIntersectionRect(region, clip);
            if (NSIsEmptyRect(clip)) continue;
        }
        NSNumber *key = @(item.id);
        if ([keep containsObject:key]) continue;
        [keep addObject:key];
        size_t start = i;
        if (item.kind == LilSegment)
            while (i+1 < count && items[i+1].kind == LilSegment && items[i+1].group == item.group) ++i;
        NSInteger length = (NSInteger)(i-start+1);
        LilMount *mount = _views[key];
        if (mount && ![mount matches:items+start count:length]) {
            if (mount.view == composing) continue;
            [self remove:key];
            mount = nil;
        }
        if (!mount) {
            mount = [LilMount new];
            mount.kind = item.kind;
            mount.view = [self create:items+start count:length];
            mount.viewport = [[LilViewport alloc] initWithFrame:NSZeroRect];
            [mount.viewport addSubview:mount.view];
            _views[key] = mount;
            [self insert:mount];
        }
        // A new control needs a size for text input, but its viewport stays
        // empty until the matching canvas is ready. Existing controls stay put.
        if (!_deferPlacement) [mount.viewport applyClip:clip];
        NSView *view = mount.view;
        if (item.kind == LilGlass) {
            if (!_deferPlacement && !NSEqualRects(view.frame, bounds(item))) view.frame = bounds(item);
            continue;
        }
        NSControl *control = (NSControl *)view;
        if (item.kind != LilImage) [children addObject:control];
        if (item.kind != LilSegment) {
            [self configure:mount item:item];
            if (item.id == focused && item.kind != LilImage && control.enabled) focus = control;
            continue;
        }
        NSSegmentedControl *seg = (NSSegmentedControl *)view;
        NSRect slot = bounds(item);
        NSInteger selected = -1;
        BOOL anyEnabled = NO;
        for (NSInteger j = 0; j < length; ++j) {
            LilControlSpec part = items[start+j];
            NSString *label = string(part.label);
            BOOL enabled = (part.flags & LilEnabled) != 0;
            anyEnabled |= enabled;
            if (enabled && part.id == focused) {
                focus = seg;
                focusedSegment = j;
            }
            if (![[seg labelForSegment:j] isEqual:label]) [seg setLabel:label forSegment:j];
            if ([seg isEnabledForSegment:j] != enabled) [seg setEnabled:enabled forSegment:j];
            if (part.flags & LilSelected) selected = j;
            slot = NSUnionRect(slot, bounds(part));
        }
        if (seg.enabled != anyEnabled) seg.enabled = anyEnabled;
        mount.selection = selected;
        [mount applySelection];
        NSRect frame = fitted(seg, slot);
        if (!_deferPlacement && !NSEqualRects(seg.frame, frame)) seg.frame = frame;
    }
    // A resize can temporarily clip a field out of the layout. Keep its
    // editor and focus until the input method commits or cancels the mark.
    if (composing) {
        [keep addObject:@(composing.tag)];
        if (![children containsObject:composing]) {
            [_views[@(composing.tag)].viewport applyClip:NSZeroRect];
            [children addObject:composing];
        }
        focus = composing;
    }
    if (keep.count < _views.count) {
        for (NSNumber *key in _views.allKeys)
            if (![keep containsObject:key]) [self remove:key];
    }
    if (menuCount < _menu.count)
        [_menu removeObjectsInRange:NSMakeRange(menuCount, _menu.count - menuCount)];
    _children = children;
    if (_focus != focus || (focus && !focus.currentEditor && _host.window.firstResponder == _host)) {
        if (focus.enabled) {
            [_host.window makeFirstResponder:focus];
        } else if (hadFocus && _host.window.firstResponder != _host) {
            [_host.window makeFirstResponder:_host];
        }
    }
    _focus = focus;
    _focusedSegment = focusedSegment;
    _updating = NO;
}
@end
