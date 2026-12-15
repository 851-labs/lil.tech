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

// The input method gets first chance to consume Return, Escape and arrows.
- (BOOL)control:(NSControl *)control textView:(NSTextView *)editor
    doCommandBySelector:(SEL)command {
    if (editor.hasMarkedText) return NO;
    uint32_t kind;
    if (command == @selector(insertNewline:)) kind = LilFieldSubmit;
    else if (command == @selector(cancelOperation:)) kind = LilFieldCancel;
    else if (command == @selector(moveUp:)) kind = LilFieldUp;
    else if (command == @selector(moveDown:)) kind = LilFieldDown;
    else return NO;
    _callback(_context, kind, editor.string.UTF8String);
    return YES;
}

// lil has no Edit menu. Keep the native editor responsible for the edits.
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    NSText *editor = self.currentEditor;
    NSEventModifierFlags flags = event.modifierFlags;
    if (!editor || !(flags & NSEventModifierFlagCommand) ||
        (flags & (NSEventModifierFlagControl | NSEventModifierFlagOption)))
        return [super performKeyEquivalent:event];

    NSString *key = event.charactersIgnoringModifiers.lowercaseString;
    if ([key isEqualToString:@"z"]) {
        if (flags & NSEventModifierFlagShift) [editor.undoManager redo];
        else [editor.undoManager undo];
        // Undo can change the editor without a field change notification.
        [self reportChange];
    } else if (flags & NSEventModifierFlagShift) return [super performKeyEquivalent:event];
    else if ([key isEqualToString:@"a"]) [editor selectAll:nil];
    else if ([key isEqualToString:@"c"]) [editor copy:nil];
    else if ([key isEqualToString:@"x"]) [editor cut:nil];
    else if ([key isEqualToString:@"v"]) [editor paste:nil];
    else return [super performKeyEquivalent:event];
    return YES;
}
@end
