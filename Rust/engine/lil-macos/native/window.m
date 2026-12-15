#import "window.h"
#import "access.h"
#import "appearance.h"
#import "field.h"
#import "controls.h"
#import "editor.h"
#import "watch.h"
#import <AppKit/AppKit.h>
#import <Metal/Metal.h>
#import <QuartzCore/CADisplayLink.h>
#import <QuartzCore/CAMetalLayer.h>
#import <QuartzCore/CATransaction.h>

// Keep the layer-hosting view a leaf. The parent receives canvas events
// and can mount AppKit controls above this surface without changing Metal.
@interface LilSurface : NSView
@end

@implementation LilSurface
- (NSView *)hitTest:(NSPoint)point { return nil; }
- (BOOL)isAccessibilityElement { return NO; }
@end

API_AVAILABLE(macos(14.0))
@interface LilView : LilAccessibleView <NSWindowDelegate> {
    void *_context;
    LilInput _input;
    LilFrame _render;
    CAMetalLayer *_surface;
    CADisplayLink *_link;
    LilAppearance _appearance;
    BOOL _appearanceValid;
    NSSize _lastSize;
    CGFloat _lastScale;
    BOOL _smoke, _pending, _drewFrame, _reduceMotion, _deferPlacement;
    LilField *_field;
    LilViewport *_fieldViewport;
    LilControls *_controls;
    LilEditor *_editor;
    LilViewport *_editorViewport;
    uint32_t _editorID;
    uint64_t _revision;
    LilFileWatch *_watch;
    uint32_t _fieldID;
}
@property (nonatomic) BOOL managedFocus;
@property (nonatomic) BOOL systemEditor;
@property (nonatomic) BOOL deferLayout;
- (uint32_t)send:(uint32_t)kind event:(NSEvent *)event key:(uint32_t)key
           field:(uint32_t)field text:(NSString *)text;
@end

// Only the main thread reads this. A late wake cannot call a dropped context.
static LilView *activeView API_AVAILABLE(macos(14.0));

static bool writeClipboard(NSPasteboard *board, const uint8_t *text, size_t length) {
    if (!board || !text) return false;
    NSString *string = [[NSString alloc] initWithBytes:text length:length encoding:NSUTF8StringEncoding];
    if (!string) return false;
    [board clearContents];
    return [board setString:string forType:NSPasteboardTypeString];
}

static void fieldEvent(void *context, uint32_t kind, const char *value) {
    if (@available(macOS 14.0, *)) {
        if (context == (__bridge void *)activeView)
            [activeView send:LilEdit event:nil key:kind field:0 text:@(value)];
    }
}

@implementation LilView

- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)mouseDownCanMoveWindow { return NO; }

- (BOOL)writeText:(const uint8_t *)text length:(size_t)length {
    return !_smoke && writeClipboard(NSPasteboard.generalPasteboard, text, length);
}

- (BOOL)watch:(const char *)path {
    if (!path) {
        [_watch invalidate];
        _watch = nil;
        return YES;
    }
    if (_watch) return NO;
    __weak LilView *view = self;
    _watch = [[LilFileWatch alloc] initWithPath:path onChange:^{
        [view send:LilFileChanged event:nil];
    }];
    return _watch != nil;
}

- (LilViewport *)newViewport:(NSRect)clip {
    LilViewport *viewport = [[LilViewport alloc] initWithFrame:NSZeroRect];
    if (!_deferPlacement) [viewport applyClip:clip];
    [self addSubview:viewport];
    return viewport;
}

- (void)closeField {
    BOOL focused = _field.currentEditor != nil;
    [_field close];
    [_fieldViewport removeFromSuperview];
    _fieldViewport = nil;
    _field = nil;
    _fieldID = 0;
    if (focused) [self.window makeFirstResponder:self];
}

- (void)field:(uint32_t)identifier frame:(NSRect)frame clip:(NSRect)clip
        value:(const char *)value placeholder:(const char *)placeholder {
    if (_fieldID != identifier) {
        if (_managedFocus && self.editorIsComposing) {
            // Keep the input session alive without leaving a stale field
            // on screen when scrolling it completely out of the layout.
            if (!identifier) [_fieldViewport applyClip:NSZeroRect];
            return;
        }
        [self closeField];
        _fieldID = identifier;
        if (identifier) {
            _field = [[LilField alloc] initWithContext:(__bridge void *)self callback:fieldEvent];
            if (_managedFocus) {
                _field.managedFocus = YES;
                __weak LilView *view = self;
                _field.onTab = ^BOOL(BOOL reverse) {
                    NSEvent *key = NSApp.currentEvent;
                    LilEvent tab = {
                        .kind = LilKeyDown, .key = NSTabCharacter,
                        .time = key.type == NSEventTypeKeyDown ? key.timestamp : 0,
                        .modifiers = reverse ? LilShift : 0,
                        .repeat = key.type == NSEventTypeKeyDown && key.isARepeat,
                    };
                    return ([view deliver:tab] & LilHandled) != 0;
                };
            }
            _fieldViewport = [self newViewport:clip];
            [_field showIn:_fieldViewport frame:frame text:@(value) placeholder:@(placeholder)];
        }
    } else if (identifier) {
        if (!_deferPlacement) {
            [_fieldViewport applyClip:clip];
            _field.frame = frame;
        }
        if (_managedFocus) [_field syncText:@(value)];
    }
}

- (void)styleField:(uint32_t)identifier color:(NSColor *)color size:(CGFloat)size bold:(BOOL)bold {
    if (identifier == _fieldID) [_field applyTextColor:color size:size bold:bold];
}

- (BOOL)focusEditor:(BOOL)focused {
    if (!_editor) return NO;
    NSResponder *current = self.window.firstResponder;
    if ((current == _editor.textView) == focused) return YES;
    if ([current isKindOfClass:NSTextView.class] && [(NSTextView *)current hasMarkedText]) return NO;
    NSResponder *target = focused ? (NSResponder *)_editor.textView : self;
    return [self.window makeFirstResponder:target] && self.window.firstResponder == target;
}

- (BOOL)editorIsComposing {
    return _controls.composing || _editor.textView.hasMarkedText || [(NSTextView *)_field.currentEditor hasMarkedText];
}

// A menu action goes through NSWindow's undo manager and can skip the
// text-change callback. Both field and document delegates already suppress
// duplicates if AppKit or a keyboard shortcut also reports the change.
- (void)historyChanged:(NSNotification *)note {
    if (!NSThread.isMainThread || self != activeView) return;
    NSTextView *editor = (NSTextView *)self.window.firstResponder;
    if ([editor isKindOfClass:NSTextView.class] && editor.undoManager == note.object &&
        !editor.hasMarkedText) [editor didChangeText];
}

- (BOOL)labelEditor:(NSString *)label {
    if (!_editor || !label) return NO;
    if (![_editor.textView.accessibilityLabel isEqualToString:label])
        _editor.textView.accessibilityLabel = label;
    return YES;
}

- (void)closeEditor {
    BOOL focused = _editor && self.window.firstResponder == _editor.textView;
    [_editor close];
    [_editorViewport removeFromSuperview];
    _editorViewport = nil;
    _editor = nil;
    _editorID = 0;
    if (focused) [self.window makeFirstResponder:self];
}

- (BOOL)editor:(uint32_t)identifier frame:(NSRect)frame clip:(NSRect)clip
          text:(const uint8_t *)bytes length:(size_t)length revision:(uint64_t)revision {
    if (_editorID == identifier) {
        if (!identifier) return YES;
        if (!_deferPlacement) {
            [_editorViewport applyClip:clip];
            _editor.frame = frame;
        }
        if (_revision == revision) return YES;
    }
    if (self.editorIsComposing) {
        if (!identifier) [_editorViewport applyClip:NSZeroRect];
        return NO;
    }
    if (!identifier) {
        [self closeEditor];
        return YES;
    }
    NSString *text = [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
    if (!text) return NO;
    if (_editorID == identifier) {
        if (![_editor replaceText:text]) return NO;
    } else {
        [self closeEditor];
        __weak LilView *view = self;
        _editor = [[LilEditor alloc] initWithFrame:frame text:text onChange:^(NSString *value) {
            [view send:LilEdit event:nil key:LilFieldChanged field:identifier text:value];
        }];
        _editorID = identifier;
        _editor.managedFocus = _managedFocus;
        if (_systemEditor) [_editor useSystemStyle];
        if (_managedFocus) _editor.onAccessibilityFocus = ^{
            if (!view.editorIsComposing)
                [view send:LilActivateControl event:nil key:identifier field:0 text:nil];
        };
        _editor.textView.accessibilityIdentifier = [NSString stringWithFormat:@"lil.editor.%u", identifier];
        _editorViewport = [self newViewport:clip];
        [_editorViewport addSubview:_editor];
        if (!_managedFocus) [self.window makeFirstResponder:_editor.textView];
    }
    _revision = revision;
    return YES;
}

- (void)controls:(const LilControlSpec *)items count:(size_t)count focused:(uint32_t)focused {
    if (!_controls && count) {
        _controls = [[LilControls alloc] initWithHost:self];
        __weak LilView *view = self;
        _controls.activate = ^BOOL(uint32_t identifier) {
            if (view.editorIsComposing) return NO;
            return ([view send:LilActivateControl event:nil key:identifier field:0 text:nil] & LilHandled) != 0;
        };
        _controls.edit = ^(uint32_t identifier, uint32_t command, NSString *value) {
            [view send:LilEdit event:nil key:command field:identifier text:value];
        };
        _controls.tab = ^BOOL(BOOL reverse) {
            LilEvent event = { .kind = LilKeyDown, .key = NSTabCharacter, .modifiers = reverse ? LilShift : 0 };
            return ([view deliver:event] & LilHandled) != 0;
        };
    }
    _controls.deferPlacement = _deferPlacement;
    [_controls update:items count:count focused:focused];
}

- (NSMenu *)menuForEvent:(NSEvent *)event {
    NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
    return [_controls menuAtPoint:p] ?: [super menuForEvent:event];
}

- (NSArray *)accessibilityChildren {
    NSArray *items = super.accessibilityChildren;
    if (_controls.children.count) items = [items arrayByAddingObjectsFromArray:_controls.children];
    if (_editor) items = [items arrayByAddingObject:_editor];
    return _field ? [items arrayByAddingObject:_field] : items;
}

- (id)accessibilityFocusedUIElement {
    if (_editor && self.window.firstResponder == _editor.textView) return _editor.textView;
    if (_controls.focus) return _controls.focus;
    return _field.currentEditor ? _field : super.accessibilityFocusedUIElement;
}

- (id)accessibilityHitTest:(NSPoint)point {
    if (LilVisibleAtScreenPoint(_field, point)) return _field;
    if (LilVisibleAtScreenPoint(_editor, point)) return _editor.textView;
    for (NSControl *child in _controls.children.reverseObjectEnumerator)
        if (LilVisibleAtScreenPoint(child, point))
            return [child accessibilityHitTest:point] ?: child;
    return [super accessibilityHitTest:point];
}

- (void)requestFrame {
    _pending = YES;
    _link.paused = !_smoke && !(self.window.occlusionState & NSWindowOcclusionStateVisible);
}

- (void)displayFrame:(CADisplayLink *)link {
    if (self != activeView || !_pending || link.paused) return;
    @autoreleasepool {
        id<CAMetalDrawable> drawable = _surface.nextDrawable;
        // The layer can have one old drawable queued during a resize.
        CGSize pixels = _surface.drawableSize;
        if (!drawable || drawable.texture.width != pixels.width ||
            drawable.texture.height != pixels.height) return;
        NSSize size = self.bounds.size;
        // Consume the request first so a request during rendering survives.
        _pending = NO;
        // The callback positions AppKit views and presents their Metal backdrop.
        // Both must reach the window server in the same transaction.
        [CATransaction begin];
        BOOL more = _render(_context, CACurrentMediaTime(), size.width, size.height,
                            _surface.contentsScale, (__bridge void *)drawable);
        [CATransaction commit];
        _drewFrame = YES;
        if (more) [self requestFrame];
        else if (!_pending) link.paused = YES;
    }
}

- (uint32_t)send:(uint32_t)kind event:(NSEvent *)event {
    return [self send:kind event:event key:0 field:0 text:nil];
}

- (BOOL)activateAccessibilityItem:(LilAXItem)item {
    if (_managedFocus && self.editorIsComposing) return NO;
    uint32_t kind;
    switch (item.kind) {
        case LilAXTab: kind = LilActivateTab; break;
        case LilAXPane: kind = LilFocusPane; break;
        case LilAXOption: kind = LilActivateOption; break;
        case LilAXRow:
        case LilAXButton: kind = LilActivateControl; break;
        default: return NO;
    }
    return ([self send:kind event:nil key:item.id field:0 text:nil] & LilHandled) != 0;
}

- (uint32_t)send:(uint32_t)kind event:(NSEvent *)event key:(uint32_t)key
           field:(uint32_t)field text:(NSString *)text {
    LilEvent e = {
        .time = event.timestamp,
        .kind = kind, .key = key, .field_id = kind == LilEdit ? (field ?: _fieldID) : 0,
        .text = text.UTF8String, .text_len = [text lengthOfBytesUsingEncoding:NSUTF8StringEncoding],
    };
    NSEventModifierFlags flags = event.modifierFlags;
    if (flags & NSEventModifierFlagCommand) e.modifiers |= LilCommand;
    if (flags & NSEventModifierFlagShift) e.modifiers |= LilShift;
    if (flags & NSEventModifierFlagOption) e.modifiers |= LilOption;
    if (flags & NSEventModifierFlagControl) e.modifiers |= LilControl;
    if (kind == LilKeyDown) {
        // Re-translating an arrow returns an ASCII control code. Preserve
        // AppKit's function keys while removing Shift from printable keys.
        NSString *key = event.charactersIgnoringModifiers;
        if (key.length == 1 && [key characterAtIndex:0] < NSUpArrowFunctionKey)
            key = [event charactersByApplyingModifiers:0] ?: key;
        if (key.length == 1) e.key = [key.lowercaseString characterAtIndex:0];
        e.repeat = event.isARepeat;
    } else if (event) {
        NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
        e.x = p.x;
        e.y = p.y;
        if (kind == LilScroll)
            e.scroll = -event.scrollingDeltaY * (event.hasPreciseScrollingDeltas ? 1 : 32);
        if (event.type == NSEventTypeMouseExited) e.x = e.y = -1;
    }
    return [self deliver:e];
}

- (uint32_t)deliver:(LilEvent)e {
    if (self != activeView) return 0;
    // NSEvent and Core Animation use uptime in seconds. Preserve the gaps
    // between queued pointer samples so a delayed drag keeps its velocity.
    double now = CACurrentMediaTime();
    if (!isfinite(e.time) || e.time <= 0 || e.time > now) e.time = now;
    e.width = self.bounds.size.width;
    e.height = self.bounds.size.height;
    e.scale = _surface.contentsScale;
    e.reduce_motion = _reduceMotion;
    // Tab, text and accessibility may need an immediate response. A host
    // that also updates controls in its frame can leave placement until then.
    BOOL previous = _deferPlacement;
    _deferPlacement = _deferLayout;
    uint32_t response = _input(_context, &e);
    _deferPlacement = previous;
    if (response & LilCloseWindow) {
        // A resize callback can run during setup, before NSApp starts.
        dispatch_async(dispatch_get_main_queue(), ^{ [self.window close]; });
    } else if (response & LilRedraw) [self requestFrame];
    return response;
}

// AppKit owns text selection. Let the app focus the matching control
// without treating the click as a second press in the surrounding view.
- (void)editorPressed:(NSEvent *)event {
    if (!_editor || event.window != self.window || self.editorIsComposing) return;
    NSPoint p = [self.superview convertPoint:event.locationInWindow fromView:nil];
    NSView *hit = [self hitTest:p];
    if ([hit isDescendantOf:_editor.textView])
        [self send:LilActivateControl event:nil key:_editorID field:0 text:nil];
}

- (BOOL)handleKey:(NSEvent *)event {
    NSResponder *responder = self.window.firstResponder;
    if ([responder isKindOfClass:NSTextView.class]) {
        NSEventModifierFlags flags = event.modifierFlags;
        if (!(flags & NSEventModifierFlagCommand)) return NO;
        if (_managedFocus) {
            if ([(NSTextView *)responder hasMarkedText]) return NO;
            NSString *key = event.charactersIgnoringModifiers.lowercaseString;
            NSString *editing = (flags & NSEventModifierFlagShift) ? @"z" : @"acvxz";
            if (!(flags & (NSEventModifierFlagControl | NSEventModifierFlagOption)) &&
                key.length == 1 && [editing containsString:key]) return NO;
        }
    }
    if (!(event.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagOption |
                                 NSEventModifierFlagShift | NSEventModifierFlagControl)) &&
        event.charactersIgnoringModifiers.length == 1) {
        unichar key = [event.charactersIgnoringModifiers characterAtIndex:0];
        if ((key == NSLeftArrowFunctionKey || key == NSRightArrowFunctionKey) &&
            [_controls moveSegment:key == NSLeftArrowFunctionKey ? -1 : 1]) return YES;
    }
    return ([self send:LilKeyDown event:event] & LilHandled) != 0;
}

- (void)mouseDown:(NSEvent *)event {
    if ([self send:LilMouseDown event:event] & LilDragWindow) {
        if (event.clickCount == 2) [self.window performZoom:nil];
        else [self.window performWindowDragWithEvent:event];
    }
}

- (void)mouseDragged:(NSEvent *)event { [self send:LilMouseDragged event:event]; }
- (void)mouseUp:(NSEvent *)event { [self send:LilMouseUp event:event]; }
- (void)scrollWheel:(NSEvent *)event { [self send:LilScroll event:event]; }
- (void)mouseEntered:(NSEvent *)event { [self mouseMoved:event]; }
- (void)mouseExited:(NSEvent *)event { [self mouseMoved:event]; }

- (void)mouseMoved:(NSEvent *)event {
    if (_field || _editor) {
        NSPoint point = [self.window convertPointToScreen:event.locationInWindow];
        if (LilVisibleAtScreenPoint(_editor, point)) return;
        if (LilVisibleAtScreenPoint(_field, point)) {
            [NSCursor.IBeamCursor set];
            return;
        }
    }
    uint32_t response = [self send:LilMouseMoved event:event];
    if (response & LilColumnCursor) [NSCursor.resizeLeftRightCursor set];
    else if (response & LilRowCursor) [NSCursor.resizeUpDownCursor set];
    else [NSCursor.arrowCursor set];
}

- (void)windowDidResignKey:(NSNotification *)note { [self send:LilCancel event:nil]; }
- (void)windowDidChangeOcclusionState:(NSNotification *)note {
    // Smoke windows are always invisible. Occlusion only gates visible windows.
    if (!_smoke) [self requestFrame];
}
- (void)windowDidChangeBackingProperties:(NSNotification *)note {
    [self updateSize];
    // A visible window can also change color profile at the same scale.
    if (!_smoke) [self requestFrame];
}
- (void)windowDidResize:(NSNotification *)note { [self updateSize]; }

- (void)updateSize {
    NSSize size = self.bounds.size;
    CGFloat scale = self.window.backingScaleFactor;
    CGSize pixels = CGSizeMake(round(size.width * scale), round(size.height * scale));
    if (NSEqualSizes(size, _lastSize) && scale == _lastScale &&
        CGSizeEqualToSize(pixels, _surface.drawableSize)) return;
    _lastSize = size;
    _lastScale = scale;
    _surface.contentsScale = scale;
    _surface.drawableSize = pixels;
    [self send:LilResize event:nil];
    [self requestFrame];
}

- (void)setReduceMotion:(BOOL)reduceMotion {
    if (_reduceMotion == reduceMotion) return;
    _reduceMotion = reduceMotion;
    [self send:LilMotionPreference event:nil];
    [self requestFrame];
}

- (void)invalidateAppearance {
    _appearanceValid = NO;
    if (self == activeView) [self requestFrame];
}

- (void)viewDidChangeEffectiveAppearance {
    [super viewDidChangeEffectiveAppearance];
    [self invalidateAppearance];
}

- (void)colorsChanged:(NSNotification *)note { [self invalidateAppearance]; }

- (void)readAppearance:(LilAppearance *)out {
    if (!_appearanceValid) {
        LilResolveAppearance(self.effectiveAppearance, &_appearance);
        _appearanceValid = YES;
    }
    *out = _appearance;
}

- (void)motionChanged:(NSNotification *)note {
    if (note) [self invalidateAppearance];
    // AppKit also posts this notification for other accessibility settings.
    [self setReduceMotion:NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion];
}

- (void)windowWillClose:(NSNotification *)note {
    activeView = nil;
    [_watch invalidate];
    [self closeEditor];
    [self closeField];
    [_controls close];
    [self updateAccessibility:NULL count:0 activeTab:0 focusedPane:0];
    [_link invalidate];
    _link = nil;
    [NSApp stop:nil];
    // stop: waits for the next app event. A command or test timer can
    // close an idle window, so wake AppKit's own queue without user input.
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
        location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
        context:nil subtype:0 data1:0 data2:0] atStart:YES];
}

- (int)run:(NSWindow *)window device:(id<MTLDevice>)device smoke:(uint32_t)smokeMS
   context:(void *)context input:(LilInput)input frame:(LilFrame)frame {
    _context = context;
    _input = input;
    _render = frame;
    _smoke = smokeMS != 0;
    _surface = CAMetalLayer.layer;
    _surface.device = device;
    _surface.pixelFormat = MTLPixelFormatBGRA8Unorm;
    _surface.presentsWithTransaction = YES;
    self.wantsLayer = YES;
    LilSurface *canvas = [[LilSurface alloc] initWithFrame:self.bounds];
    canvas.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    canvas.layer = _surface;
    canvas.wantsLayer = YES;
    [self addSubview:canvas];
    window.contentView = self;
    window.delegate = self;
    [window makeFirstResponder:self];
    [self addTrackingArea:[[NSTrackingArea alloc] initWithRect:NSZeroRect
        options:NSTrackingInVisibleRect | NSTrackingActiveInKeyWindow |
                NSTrackingMouseEnteredAndExited | NSTrackingMouseMoved
        owner:self userInfo:nil]];

    // Handle equivalents once, before AppKit turns Cmd-W or Ctrl-Tab into
    // native window actions. Unbound keys still reach the app menu.
    NSEventMask mask = NSEventMaskKeyDown;
    if (_managedFocus && !_smoke) mask |= NSEventMaskLeftMouseDown;
    id keys = [NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^NSEvent *(NSEvent *event) {
        if (event.type == NSEventTypeLeftMouseDown) [self editorPressed:event];
        else if (window.keyWindow && [self handleKey:event]) return nil;
        return event;
    }];
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    [center addObserver:self selector:@selector(motionChanged:)
                   name:NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification object:nil];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(colorsChanged:)
        name:NSSystemColorsDidChangeNotification object:nil];
    NSArray *historyChanges = _systemEditor ?
        @[NSUndoManagerDidUndoChangeNotification, NSUndoManagerDidRedoChangeNotification] : nil;
    for (NSNotificationName name in historyChanges)
        [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(historyChanged:) name:name object:nil];
    activeView = self;
    // Use the view's clock and acquire the drawable ourselves. In a mixed
    // AppKit/Metal window CAMetalDisplayLink's prequeued drawable can trail
    // the controls even when presentsWithTransaction is enabled.
    _link = [self displayLinkWithTarget:self selector:@selector(displayFrame:)];
    _reduceMotion = NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    [self updateSize];
    [_link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    NSTimer *timeout = nil;
    if (_smoke) {
        // WindowServer must composite the layer to recycle its drawables.
        // Keep it invisible, noninteractive and behind the other windows.
        window.alphaValue = 0;
        window.animationBehavior = NSWindowAnimationBehaviorNone;
        window.ignoresMouseEvents = YES;
        window.hasShadow = NO;
        [window orderBack:nil];
        timeout = [NSTimer scheduledTimerWithTimeInterval:smokeMS / 1000.0 repeats:NO
            block:^(__unused NSTimer *timer) { [window close]; }];
    } else {
        [window makeKeyAndOrderFront:nil];
        [self requestFrame];
        [NSApp activate];
    }
    [NSApp run];
    // Also tear down on an external stop. No callback can outlive context.
    activeView = nil;
    [_watch invalidate];
    [self closeEditor];
    [self closeField];
    [_controls close];
    [_link invalidate];
    [timeout invalidate];
    [center removeObserver:self];
    [NSNotificationCenter.defaultCenter removeObserver:self name:NSSystemColorsDidChangeNotification object:nil];
    for (NSNotificationName name in historyChanges)
        [NSNotificationCenter.defaultCenter removeObserver:self name:name object:nil];
    if (keys) [NSEvent removeMonitor:keys];
    window.delegate = nil;
    return _smoke && !_drewFrame ? 2 : 0;
}
@end

// NSWindow can validate Undo even while an input method owns a marked range.
// Preserve AppKit's validation and leave that range to the input method.
@interface LilEditItem : NSMenuItem
@end
@implementation LilEditItem
- (BOOL)isEnabled { return super.isEnabled && !lil_window_editor_is_composing(); }
@end

static void addEditItem(NSMenu *menu, NSString *title, SEL action, NSString *key) {
    [menu addItem:[[LilEditItem alloc] initWithTitle:title action:action keyEquivalent:key]];
}

static NSMenu *applicationMenu(NSWindow *window, BOOL systemStyle) {
    NSMenu *menu = [[NSMenu alloc] initWithTitle:window.title];
    NSString *quit = [@"Quit " stringByAppendingString:window.title];
    [menu addItemWithTitle:quit action:@selector(performClose:) keyEquivalent:@"q"].target = window;
    NSMenu *bar = [NSMenu new];
    [bar addItemWithTitle:window.title action:NULL keyEquivalent:@""].submenu = menu;
    if (systemStyle) {
        // Leave targets unset. AppKit validates each item against the current
        // responder, including the field editor shared by search controls.
        NSMenu *edit = [[NSMenu alloc] initWithTitle:@"Edit"];
        addEditItem(edit, @"Undo", @selector(undo:), @"z");
        addEditItem(edit, @"Redo", @selector(redo:), @"Z");
        [edit addItem:NSMenuItem.separatorItem];
        addEditItem(edit, @"Cut", @selector(cut:), @"x");
        addEditItem(edit, @"Copy", @selector(copy:), @"c");
        addEditItem(edit, @"Paste", @selector(paste:), @"v");
        addEditItem(edit, @"Select All", @selector(selectAll:), @"a");
        [bar addItemWithTitle:edit.title action:NULL keyEquivalent:@""].submenu = edit;
    }
    return bar;
}

int lil_window_run(void *context, void *device, LilWindowOptions options,
                   LilInput input, LilFrame frame) {
    if (@available(macOS 14.0, *)) {
        if (!NSThread.isMainThread || activeView) return 1;
    } else {
        return 1;
    }
    @autoreleasepool {
        if (!options.title || !input || !frame) return 1;
        NSString *title = [NSString stringWithUTF8String:options.title];
        if (!title.length) return 1;
        id<MTLDevice> gpu = device ? (__bridge id<MTLDevice>)device : MTLCreateSystemDefaultDevice();
        if (!gpu) return 1;
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:options.smoke_ms ? NSApplicationActivationPolicyProhibited
                                        : NSApplicationActivationPolicyRegular];
        [app finishLaunching];
        NSRect rect = NSMakeRect(0, 0, options.width, options.height);
        NSWindowStyleMask style = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
            NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable;
        if (!options.standard_titlebar) style |= NSWindowStyleMaskFullSizeContentView;
        NSWindow *window = [[NSWindow alloc] initWithContentRect:rect styleMask:style
            backing:NSBackingStoreBuffered defer:NO];
        window.releasedWhenClosed = NO;
        window.title = title;
        if (!options.standard_titlebar) {
            window.titleVisibility = NSWindowTitleHidden;
            window.titlebarAppearsTransparent = YES;
            window.titlebarSeparatorStyle = NSTitlebarSeparatorStyleNone;
        }
        window.tabbingMode = NSWindowTabbingModeDisallowed;
        window.contentMinSize = NSMakeSize(options.min_width, options.min_height);
        [window center];
        LilView *view = [[LilView alloc] initWithFrame:rect];
        view.managedFocus = options.managed_focus;
        view.deferLayout = options.defer_layout;
        view.systemEditor = options.standard_titlebar || options.system_editor;
        if (!options.smoke_ms) app.mainMenu = applicationMenu(window, view.systemEditor);
        return [view run:window device:gpu smoke:options.smoke_ms context:context input:input frame:frame];
    }
}

void lil_window_controls(const LilControlSpec *items, size_t count, uint32_t focused) {
    if (@available(macOS 14.0, *)) {
        if (NSThread.isMainThread) [activeView controls:items count:count focused:focused];
    }
}

bool lil_window_appearance(LilAppearance *out) {
    if (@available(macOS 14.0, *)) {
        if (!NSThread.isMainThread || !activeView || !out) return false;
        [activeView readAppearance:out];
        return true;
    }
    return false;
}

void lil_window_wake(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (@available(macOS 14.0, *)) [activeView send:LilCommandsReady event:nil];
    });
}

bool lil_window_copy_text(const uint8_t *text, size_t length) {
    if (@available(macOS 14.0, *)) {
        return NSThread.isMainThread && [activeView writeText:text length:length];
    }
    return false;
}

bool lil_window_watch(const char *path) {
    if (@available(macOS 14.0, *)) {
        return NSThread.isMainThread && [activeView watch:path];
    }
    return false;
}

void lil_window_accessibility(const LilAXItem *items, size_t count,
                              uint32_t active_tab, uint32_t focused_pane,
                              const char *const *labels, uint32_t selected_row) {
    if (@available(macOS 14.0, *)) {
        if (NSThread.isMainThread)
            [activeView updateAccessibility:items count:count labels:labels selected:active_tab
                                focusedPane:focused_pane selectedRow:selected_row modal:NO];
    }
}

void lil_window_options(const LilAXItem *items, size_t count,
                        const char *const *labels, uint32_t selected) {
    if (@available(macOS 14.0, *)) {
        if (NSThread.isMainThread)
            [activeView updateAccessibility:items count:count labels:labels selected:selected
                                focusedPane:0 selectedRow:0 modal:YES];
    }
}

static NSRect textClip(NSRect frame, const float *clip) {
    return clip ? NSMakeRect(clip[0], clip[1], clip[2], clip[3]) : frame;
}

void lil_window_field(uint32_t identifier, float x, float y, float width, float height,
                      const char *value, const char *placeholder, const float *clip) {
    if (@available(macOS 14.0, *)) {
        NSRect frame = NSMakeRect(x, y, width, height);
        if (NSThread.isMainThread)
            [activeView field:identifier frame:frame clip:textClip(frame, clip)
                        value:value placeholder:placeholder];
    }
}

void lil_window_set_field_style(uint32_t identifier, float r, float g, float b, float a,
                                float size, bool bold) {
    if (@available(macOS 14.0, *)) {
        if (NSThread.isMainThread)
            [activeView styleField:identifier color:[NSColor colorWithSRGBRed:r green:g blue:b alpha:a]
                              size:size bold:bold];
    }
}

bool lil_window_editor(uint32_t identifier, float x, float y, float width, float height,
                       const uint8_t *text, size_t length, uint64_t revision, const float *clip) {
    if (@available(macOS 14.0, *)) {
        NSRect frame = NSMakeRect(x, y, width, height);
        return NSThread.isMainThread && [activeView editor:identifier frame:frame clip:textClip(frame, clip)
                                                      text:text length:length revision:revision];
    }
    return false;
}

bool lil_window_set_editor_label(const char *label) {
    if (@available(macOS 14.0, *)) {
        return NSThread.isMainThread && label && [activeView labelEditor:@(label)];
    }
    return false;
}

bool lil_window_editor_is_composing(void) {
    if (@available(macOS 14.0, *)) {
        return NSThread.isMainThread && activeView.editorIsComposing;
    }
    return false;
}

void lil_window_view_accessibility(const LilAXItem *items, size_t count,
                                   const char *const *labels, const char *const *values,
                                   uint32_t focused) {
    if (@available(macOS 14.0, *)) {
        if (NSThread.isMainThread)
            [activeView updateViewAccessibility:items count:count labels:labels
                                         values:values focused:focused];
    }
}

bool lil_window_focus_editor(bool focused) {
    if (@available(macOS 14.0, *)) {
        return NSThread.isMainThread && [activeView focusEditor:focused];
    }
    return false;
}
