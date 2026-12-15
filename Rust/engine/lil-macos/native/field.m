#import "field.h"

@implementation LilField {
    void *_context;
    LilFieldCallback _callback;
    NSString *_reported;
}

- (instancetype)initWithContext:(void *)context callback:(LilFieldCallback)callback {
    self = [super initWithFrame:NSZeroRect];
    if (self) {
        _context = context;
        _callback = callback;
        self.bezeled = NO;
        self.bordered = NO;
        self.drawsBackground = NO;
        self.focusRingType = NSFocusRingTypeNone;
        self.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
        self.font = [NSFont systemFontOfSize:15];
        self.cell.usesSingleLineMode = YES;
        self.cell.scrollable = YES;
    }
    return self;
}

- (void)showIn:(NSView *)host frame:(NSRect)frame text:(NSString *)text
   placeholder:(NSString *)placeholder {
    if (self.superview != host) {
        [self close];
        _reported = [text copy];
        self.stringValue = text;
        self.placeholderString = placeholder;
        self.accessibilityLabel = placeholder;
        // AppKit exposes the cell as the focused accessibility element.
        self.cell.accessibilityLabel = placeholder;
        self.delegate = self;
        [host addSubview:self];
    }
    self.frame = frame;
    if (!self.currentEditor) {
        [host.window makeFirstResponder:self];
        NSTextView *editor = (NSTextView *)self.currentEditor;
        editor.allowsUndo = YES;
        editor.selectedRange = NSMakeRange(editor.string.length, 0);
    }
}

- (void)setFrame:(NSRect)frame {
    if (NSEqualRects(frame, self.frame)) return;
    [super setFrame:frame];
    [self.currentEditor.inputContext invalidateCharacterCoordinates];
}

- (void)applyTextColor:(NSColor *)color size:(CGFloat)size bold:(BOOL)bold {
    NSTextView *editor = (NSTextView *)self.currentEditor;
    if (editor.hasMarkedText) return;
    NSFont *font = [NSFont systemFontOfSize:size weight:bold ? NSFontWeightBold : NSFontWeightRegular];
    if (!self.appearance && [self.textColor isEqual:color] && [self.font isEqual:font]) return;

    self.appearance = nil;
    self.font = font;
    self.textColor = color;
    NSColor *hint = [color colorWithAlphaComponent:color.alphaComponent * 0.55];
    self.placeholderAttributedString = [[NSAttributedString alloc] initWithString:self.accessibilityLabel ?: @""
        attributes:@{NSForegroundColorAttributeName:hint, NSFontAttributeName:font}];
    [editor.inputContext invalidateCharacterCoordinates];
}

- (void)syncText:(NSString *)text {
    if ([_reported isEqualToString:text]) return;
    NSTextView *editor = (NSTextView *)self.currentEditor;
    if (!editor) {
        _reported = [text copy];
        self.stringValue = text;
        return;
    }
    if (editor.hasMarkedText || ![_reported isEqualToString:editor.string]) return;

    // Keep the change in the field's own undo history. AppKit may notify
    // the delegate synchronously, so advance the reported value first.
    NSString *prior = _reported;
    _reported = [text copy];
    if (!LilReplaceFieldText(editor, text)) _reported = prior;
}

- (void)close {
    // Resigning first responder can commit marked text. Don't call back
    // into the host while it is dismissing this field.
    self.delegate = nil;
    if (self.currentEditor) [self.window makeFirstResponder:self.superview];
    [self removeFromSuperview];
}

- (void)reportChange {
    NSTextView *editor = (NSTextView *)self.currentEditor;
    if (!editor || editor.hasMarkedText || [_reported isEqualToString:editor.string]) return;
    _reported = [editor.string copy];
    _callback(_context, LilFieldChanged, _reported.UTF8String);
}

- (void)controlTextDidChange:(NSNotification *)note { [self reportChange]; }

// A mouse or accessibility request can change focus without a host command.
- (BOOL)control:(NSControl *)control textShouldEndEditing:(NSText *)editor {
    return !_managedFocus || ![(NSTextView *)editor hasMarkedText];
}

// The input method gets first chance to consume Return, Escape and arrows.
- (BOOL)control:(NSControl *)control textView:(NSTextView *)editor
    doCommandBySelector:(SEL)command {
    if (editor.hasMarkedText) return NO;
    if (_onTab && (command == @selector(insertTab:) || command == @selector(insertBacktab:)))
        return _onTab(command == @selector(insertBacktab:));
    uint32_t kind;
    if (command == @selector(insertNewline:)) kind = LilFieldSubmit;
    else if (command == @selector(cancelOperation:)) kind = LilFieldCancel;
    else if (command == @selector(moveUp:)) kind = LilFieldUp;
    else if (command == @selector(moveDown:)) kind = LilFieldDown;
    else return NO;
    _callback(_context, kind, editor.string.UTF8String);
    return YES;
}

- (BOOL)performKeyEquivalent:(NSEvent *)event {
    return LilFieldKeyEquivalent(self, event) || [super performKeyEquivalent:event];
}
@end

BOOL LilReplaceFieldText(NSTextView *editor, NSString *text) {
    [editor breakUndoCoalescing];
    // Several model changes can share one AppKit event.
    NSUndoManager *history = editor.undoManager;
    BOOL separate = history.groupsByEvent && !history.groupingLevel;
    if (separate) {
        history.groupsByEvent = NO;
        [history beginUndoGrouping];
    }
    BOOL replaced = [editor performValidatedReplacementInRange:NSMakeRange(0, editor.string.length)
        withAttributedString:[[NSAttributedString alloc] initWithString:text]];
    [editor breakUndoCoalescing];
    if (separate) {
        [history endUndoGrouping];
        history.groupsByEvent = YES;
    }
    return replaced;
}

// Standalone fields and canvas windows also work without an Edit menu.
BOOL LilFieldKeyEquivalent(NSTextField *field, NSEvent *event) {
    NSTextView *editor = (NSTextView *)field.currentEditor;
    NSEventModifierFlags flags = event.modifierFlags;
    if (!editor || editor.hasMarkedText || !(flags & NSEventModifierFlagCommand) ||
        (flags & (NSEventModifierFlagControl | NSEventModifierFlagOption)))
        return NO;

    NSString *key = event.charactersIgnoringModifiers.lowercaseString;
    if ([key isEqualToString:@"z"]) {
        if (flags & NSEventModifierFlagShift) [editor.undoManager redo];
        else [editor.undoManager undo];
        // Undo can change the editor without a field change notification.
        if ([field.delegate respondsToSelector:@selector(controlTextDidChange:)])
            [field.delegate controlTextDidChange:[NSNotification
                notificationWithName:NSControlTextDidChangeNotification object:field]];
    } else if (flags & NSEventModifierFlagShift) return NO;
    else if ([key isEqualToString:@"a"]) [editor selectAll:nil];
    else if ([key isEqualToString:@"c"]) [editor copy:nil];
    else if ([key isEqualToString:@"x"]) [editor cut:nil];
    else if ([key isEqualToString:@"v"]) [editor paste:nil];
    else return NO;
    return YES;
}
