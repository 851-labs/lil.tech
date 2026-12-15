#import "controls.h"
#import "field.h"

// A search field stays mounted while it is unfocused so the placeholder,
// cancel button, selection and search menu all belong to the same field.
@interface LilSearchField : NSSearchField
@property (nonatomic, copy) void (^onFocus)(void);
@property (nonatomic, copy) NSString *committed;
@end

@implementation LilSearchField
- (BOOL)becomeFirstResponder {
    BOOL accepted = [super becomeFirstResponder];
    if (accepted && self.onFocus) self.onFocus();
    return accepted;
}
- (void)syncValue:(NSString *)value {
    NSTextView *editor = (NSTextView *)self.currentEditor;
    if (editor.hasMarkedText || [self.committed isEqual:value]) return;
    self.committed = value;
    if (editor) {
        [editor breakUndoCoalescing];
        [editor performValidatedReplacementInRange:NSMakeRange(0, editor.string.length)
            withAttributedString:[[NSAttributedString alloc] initWithString:value]];
        [editor breakUndoCoalescing];
    } else {
        self.stringValue = value;
    }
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
@property (nonatomic, copy) NSColor *fill;
@end
@implementation LilKeyButton
- (void)drawRect:(NSRect)dirtyRect {
    CGFloat radius = MIN(self.bounds.size.width, self.bounds.size.height) * 0.5;
    NSBezierPath *shape = [NSBezierPath bezierPathWithRoundedRect:self.bounds
        xRadius:radius yRadius:radius];
    NSColor *color = self.fill;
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
    NSMutableDictionary<NSNumber *, NSView *> *_views;
    NSMutableDictionary<NSNumber *, NSNumber *> *_kinds;
    NSMutableDictionary<NSNumber *, NSArray<NSNumber *> *> *_segments;
    NSMutableArray<NSMenuItem *> *_menu;
    NSArray<NSValue *> *_menuBounds;
    NSArray<NSControl *> *_children;
    __weak NSControl *_focus;
    BOOL _updating;
}

- (instancetype)initWithHost:(NSView *)host {
    if ((self = [super init])) {
        _host = host;
        _views = [NSMutableDictionary dictionary];
        _kinds = [NSMutableDictionary dictionary];
        _segments = [NSMutableDictionary dictionary];
        _children = @[];
    }
    return self;
}

- (NSArray<NSControl *> *)children { return _children; }
- (NSControl *)focus { return _focus; }

- (BOOL)composing {
    for (NSControl *view in _children) {
        if ([view isKindOfClass:LilSearchField.class] && [(NSTextView *)view.currentEditor hasMarkedText])
            return YES;
    }
    return NO;
}

- (void)remove:(NSNumber *)key {
    NSView *view = _views[key];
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
    [_views removeObjectForKey:key];
    [_kinds removeObjectForKey:key];
    [_segments removeObjectForKey:key];
}

- (void)close {
    _updating = YES;
    for (NSNumber *key in _views.allKeys) [self remove:key];
    _children = @[];
    _menu = nil;
    _menuBounds = nil;
    _updating = NO;
}

- (void)press:(NSControl *)sender {
    if (_updating || !sender.enabled || sender != _views[@(sender.tag)] || self.composing) return;
    uint32_t identifier = (uint32_t)sender.tag;
    if ([sender isKindOfClass:NSSegmentedControl.class]) {
        NSInteger i = [(NSSegmentedControl *)sender selectedSegment];
        NSArray<NSNumber *> *ids = _segments[@(identifier)];
        if (i < 0 || (NSUInteger)i >= ids.count) return;
        identifier = ids[i].unsignedIntValue;
    }
    if (self.activate) self.activate(identifier);
}

- (BOOL)moveSegment:(NSInteger)step {
    if (![_focus isKindOfClass:NSSegmentedControl.class] || self.composing) return NO;
    NSSegmentedControl *group = (NSSegmentedControl *)_focus;
    NSInteger next = group.selectedSegment + step;
    if (next >= 0 && next < group.segmentCount && [group isEnabledForSegment:next]) {
        group.selectedSegment = next;
        [self press:group];
    }
    return YES;
}

- (void)choose:(NSMenuItem *)item {
    if (item.enabled && self.activate && [_menu containsObject:item] && !self.composing)
        self.activate((uint32_t)item.tag);
}

- (NSMenu *)menuAtPoint:(NSPoint)point {
    NSMenu *menu = [NSMenu new];
    menu.autoenablesItems = NO;
    for (NSUInteger i = 0; i < _menu.count; ++i) {
        if (NSPointInRect(point, _menuBounds[i].rectValue)) {
            NSMenuItem *item = _menu[i];
            [item.menu removeItem:item];
            [menu addItem:item];
        }
    }
    return menu.numberOfItems ? menu : nil;
}

- (void)controlTextDidChange:(NSNotification *)notification {
    LilSearchField *field = notification.object;
    NSTextView *editor = (NSTextView *)field.currentEditor;
    NSString *text = editor ? editor.string : field.stringValue;
    if (_updating || editor.hasMarkedText || [field.committed isEqual:text]) return;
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

- (NSView *)create:(LilControlSpec)item {
    if (item.kind == LilGlass) return material();
    NSControl *control;
    if (item.kind == LilSearch) {
        LilSearchField *search = [[LilSearchField alloc] initWithFrame:NSZeroRect];
        search.delegate = self;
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
        control = [[LilImageView alloc] initWithFrame:NSZeroRect];
        control.accessibilityElement = NO;
    } else if (item.kind == LilSegment) {
        NSSegmentedControl *segments = [[NSSegmentedControl alloc] initWithFrame:NSZeroRect];
        segments.trackingMode = NSSegmentSwitchTrackingSelectOne;
        segments.segmentStyle = NSSegmentStyleRounded;
        control = segments;
    } else if (item.kind == LilFlexible) {
        LilKeyButton *button = [[LilKeyButton alloc] initWithFrame:NSZeroRect];
        button.bordered = NO;
        [button setButtonType:NSButtonTypeMomentaryPushIn];
        control = button;
    } else {
        NSButton *button = [NSButton buttonWithTitle:@"" target:self action:@selector(press:)];
        button.bezelStyle = NSBezelStylePush;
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
    return control;
}

- (void)configure:(NSControl *)control item:(LilControlSpec)item {
    NSString *label = string(item.label);
    BOOL selected = (item.flags & LilSelected) != 0;
    control.enabled = (item.flags & LilEnabled) != 0;
    if (![control.accessibilityLabel isEqual:label]) control.accessibilityLabel = label;
    NSRect frame = bounds(item);
    if (item.kind == LilSwitch) {
        NSSwitch *toggle = (NSSwitch *)control;
        toggle.state = selected ? NSControlStateValueOn : NSControlStateValueOff;
        frame = fitted(control, frame);
        CGFloat width = MIN(frame.size.width, toggle.intrinsicContentSize.width);
        frame.origin.x = NSMaxX(frame) - width;
        frame.size.width = width;
    } else if (item.kind == LilSearch) {
        LilSearchField *field = (LilSearchField *)control;
        field.placeholderString = label;
        field.cell.accessibilityLabel = label;
        [field syncValue:string(item.value)];
        frame = fitted(control, frame);
    } else if (item.kind == LilImage) {
        NSImageView *image = (NSImageView *)control;
        image.image = [NSImage imageWithSystemSymbolName:string(item.symbol) accessibilityDescription:nil];
        image.contentTintColor = selected ? NSColor.controlAccentColor : NSColor.secondaryLabelColor;
        image.imageScaling = NSImageScaleProportionallyUpOrDown;
    } else {
        NSButton *button = (NSButton *)control;
        button.title = label;
        if (item.symbol) {
            button.image = [NSImage imageWithSystemSymbolName:string(item.symbol)
                accessibilityDescription:label];
            button.imagePosition = button.image ? NSImageOnly : NSNoImage;
            button.toolTip = label;
        }
        if (item.kind == LilFlexible) {
            button.font = [NSFont monospacedDigitSystemFontOfSize:item.size weight:NSFontWeightMedium];
            LilKeyButton *key = (LilKeyButton *)button;
            key.fill = (item.flags & LilAccent) ? NSColor.selectedContentBackgroundColor :
                       (item.flags & LilOrange) ? NSColor.systemOrangeColor :
                       [NSColor.labelColor colorWithAlphaComponent:(item.flags & LilGray) ? 0.18 : 0.075];
            key.contentTintColor = (item.flags & LilAccent) ? NSColor.alternateSelectedControlTextColor :
                                   (item.flags & LilOrange) ? NSColor.blackColor : NSColor.labelColor;
            key.needsDisplay = YES;
        } else {
            button.bezelColor = item.kind == LilProminent ? NSColor.controlAccentColor : nil;
            if (item.kind != LilSymbol) frame = fitted(button, frame);
        }
    }
    if (!NSEqualRects(frame, control.frame)) control.frame = frame;
}

- (void)update:(const LilControlSpec *)items count:(size_t)count focused:(uint32_t)focused {
    _updating = YES;
    NSMutableSet *keep = [NSMutableSet set];
    NSMutableArray<NSControl *> *children = [NSMutableArray array];
    NSMutableArray<NSValue *> *menuBounds = [NSMutableArray array];
    _menu = [NSMutableArray array];
    NSControl *focus = nil;
    for (size_t i = 0; i < count; ++i) {
        LilControlSpec item = items[i];
        if (!item.id || !isfinite(item.x) || !isfinite(item.y) ||
            !isfinite(item.w) || !isfinite(item.h) || item.w <= 0 || item.h <= 0) continue;
        if (item.kind == LilContextItem) {
            NSMenuItem *entry = [[NSMenuItem alloc] initWithTitle:string(item.label)
                action:@selector(choose:) keyEquivalent:@""];
            entry.target = self;
            entry.tag = item.id;
            entry.enabled = (item.flags & LilEnabled) != 0;
            if (item.symbol) entry.image = [NSImage imageWithSystemSymbolName:string(item.symbol)
                accessibilityDescription:nil];
            [_menu addObject:entry];
            [menuBounds addObject:[NSValue valueWithRect:bounds(item)]];
            continue;
        }
        NSNumber *key = @(item.id);
        if ([keep containsObject:key]) continue;
        [keep addObject:key];
        if (_views[key] && _kinds[key].unsignedIntValue != item.kind) [self remove:key];
        NSView *view = _views[key];
        if (!view) {
            view = [self create:item];
            _views[key] = view;
            _kinds[key] = @(item.kind);
            [_host addSubview:view];
        }
        if (item.kind == LilGlass) {
            view.frame = bounds(item);
            continue;
        }
        NSControl *control = (NSControl *)view;
        if (item.kind != LilImage) [children addObject:control];
        if (item.id == focused && item.kind != LilImage) focus = control;
        if (item.kind != LilSegment) {
            [self configure:control item:item];
            continue;
        }
        NSSegmentedControl *seg = (NSSegmentedControl *)view;
        size_t start = i;
        while (i+1 < count && items[i+1].kind == LilSegment && items[i+1].group == item.group) ++i;
        NSInteger length = (NSInteger)(i-start+1);
        if (seg.segmentCount != length) seg.segmentCount = length;
        NSRect slot = bounds(item);
        NSMutableArray *ids = [NSMutableArray array];
        NSInteger selected = -1;
        for (NSInteger j = 0; j < length; ++j) {
            LilControlSpec part = items[start+j];
            [ids addObject:@(part.id)];
            if (part.id == focused) focus = control;
            [seg setLabel:string(part.label) forSegment:j];
            [seg setEnabled:(part.flags & LilEnabled) != 0 forSegment:j];
            if (part.flags & LilSelected) selected = j;
            slot = NSUnionRect(slot, bounds(part));
        }
        seg.segmentDistribution = NSSegmentDistributionFillEqually;
        seg.selectedSegment = selected;
        seg.frame = fitted(seg, slot);
        _segments[key] = ids;
    }
    for (NSNumber *key in _views.allKeys)
        if (![keep containsObject:key]) [self remove:key];
    _menuBounds = menuBounds;
    _children = children;
    if (_focus != focus || (focus && !focus.currentEditor && _host.window.firstResponder == _host)) {
        if (focus.enabled) {
            [_host.window makeFirstResponder:focus];
        } else if (_focus && (_host.window.firstResponder == _focus || _focus.currentEditor)) {
            [_host.window makeFirstResponder:_host];
        }
    }
    _focus = focus;
    _updating = NO;
}
@end
