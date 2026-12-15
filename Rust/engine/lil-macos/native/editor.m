#import "editor.h"

@interface LilDocumentView : NSTextView
@property (nonatomic, weak) LilEditor *editor;
@end

@implementation LilDocumentView
- (void)setAccessibilityFocused:(BOOL)focused {
    // Ask the host before the next edit. Applying its decision through
    // makeFirstResponder: does not send another accessibility request.
    LilEditor *editor = self.editor;
    if (focused && editor.onAccessibilityFocus) {
        if (self.window && self.window.firstResponder != self) editor.onAccessibilityFocus();
        return;
    }
    [super setAccessibilityFocused:focused];
}

// Accessibility clients may write either attribute without a focus request.
// The model accepts edits only from its focused editor.
- (BOOL)acceptAccessibilityEdit {
    if (!self.editor.onAccessibilityFocus) return YES;
    if (self.hasMarkedText) return NO;
    [self setAccessibilityFocused:YES];
    return self.window.firstResponder == self;
}

- (void)setAccessibilityValue:(id)value {
    if ([self acceptAccessibilityEdit]) [super setAccessibilityValue:value];
}

- (void)setAccessibilitySelectedText:(NSString *)text {
    if ([self acceptAccessibilityEdit]) [super setAccessibilitySelectedText:text];
}
@end

@implementation LilEditor {
    void (^_changed)(NSString *);
    NSUndoManager *_history;
    NSString *_reported;
    BOOL _splitUndoGroup;
}

- (instancetype)initWithFrame:(NSRect)frame text:(NSString *)text
                     onChange:(void (^)(NSString *))changed {
    self = [super initWithFrame:frame];
    if (!self) return nil;

    self.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    self.backgroundColor = [NSColor colorWithSRGBRed:0.09 green:0.094 blue:0.12 alpha:1];
    self.hasVerticalScroller = YES;
    self.autohidesScrollers = YES;

    LilDocumentView *body = [[LilDocumentView alloc] initWithFrame:(NSRect){NSZeroPoint, self.contentSize}];
    body.editor = self;
    _textView = body;
    _textView.richText = NO;
    _textView.importsGraphics = NO;
    _textView.allowsUndo = YES;
    _textView.backgroundColor = self.backgroundColor;
    _textView.font = [NSFont systemFontOfSize:16];
    _textView.textColor = NSColor.labelColor;
    _textView.insertionPointColor = NSColor.labelColor;
    _textView.textContainerInset = NSMakeSize(20, 16);
    _textView.textContainer.lineFragmentPadding = 0;
    _textView.minSize = NSMakeSize(0, self.contentSize.height);
    _textView.maxSize = NSMakeSize(CGFLOAT_MAX, CGFLOAT_MAX);
    _textView.horizontallyResizable = NO;
    _textView.verticallyResizable = YES;
    _textView.autoresizingMask = NSViewWidthSizable;
    _textView.textContainer.widthTracksTextView = YES;
    _textView.string = text;
    self.documentView = _textView;

    _changed = [changed copy];
    _reported = [text copy];
    _history = [NSUndoManager new];
    _textView.delegate = self;
    return self;
}

- (void)useSystemStyle {
    self.appearance = nil;
    self.backgroundColor = NSColor.textBackgroundColor;
    _textView.backgroundColor = self.backgroundColor;
    _textView.font = [NSFont preferredFontForTextStyle:NSFontTextStyleBody options:@{}];
}

- (void)setFrame:(NSRect)frame {
    if (NSEqualRects(frame, self.frame)) return;
    [super setFrame:frame];
    _textView.minSize = NSMakeSize(0, self.contentSize.height);
    [_textView.inputContext invalidateCharacterCoordinates];
}

- (NSUndoManager *)undoManagerForTextView:(NSTextView *)view { return _history; }

- (void)reportChange {
    if (!_changed || _textView.hasMarkedText || [_reported isEqualToString:_textView.string]) return;
    _reported = [_textView.string copy];
    _changed(_reported);
}

- (void)textDidChange:(NSNotification *)notification { [self reportChange]; }

- (BOOL)textView:(NSTextView *)view shouldChangeTextInRanges:(NSArray<NSValue *> *)ranges
    replacementStrings:(NSArray<NSString *> *)replacements {
    // A model edit can arrive while AppKit still has the typing group open.
    // Start a fresh group in its place and leave the final close to AppKit.
    if (_splitUndoGroup && _history.groupsByEvent && _history.groupingLevel == 1 &&
        !_history.isUndoing && !_history.isRedoing) {
        [_history endUndoGrouping];
        [_history beginUndoGrouping];
    }
    _splitUndoGroup = NO;
    return YES;
}

- (BOOL)textShouldEndEditing:(NSText *)text {
    return !_managedFocus || !_textView.hasMarkedText;
}

- (BOOL)replaceText:(NSString *)text {
    if (_textView.hasMarkedText) return NO;
    if ([_textView.string isEqualToString:text]) return YES;

    // A model edit is undoable, but shouldn't echo to its sender.
    NSRange selection = _textView.selectedRange;
    NSString *prior = _reported;
    _reported = [text copy];
    [_textView breakUndoCoalescing];
    // Isolate this replacement from both preceding and following edits.
    _splitUndoGroup = YES;
    BOOL changed = [_textView performValidatedReplacementInRange:NSMakeRange(0, _textView.string.length)
        withAttributedString:[[NSAttributedString alloc] initWithString:text]];
    [_textView breakUndoCoalescing];
    _splitUndoGroup = changed;
    if (!changed) {
        _reported = prior;
        return NO;
    }
    NSUInteger start = MIN(selection.location, text.length);
    _textView.selectedRange = NSMakeRange(start, MIN(selection.length, text.length - start));
    return YES;
}

- (BOOL)performKeyEquivalent:(NSEvent *)event {
    NSTextView *view = self.textView;
    NSEventModifierFlags flags = event.modifierFlags;
    if (self.window.firstResponder != view || view.hasMarkedText ||
        !(flags & NSEventModifierFlagCommand) ||
        (flags & (NSEventModifierFlagOption | NSEventModifierFlagControl)))
        return [super performKeyEquivalent:event];

    NSString *key = event.charactersIgnoringModifiers.lowercaseString;
    if ([key isEqualToString:@"z"]) {
        if (flags & NSEventModifierFlagShift) [_history redo];
        else [_history undo];
        [self reportChange];
    } else if (flags & NSEventModifierFlagShift) return [super performKeyEquivalent:event];
    else if ([key isEqualToString:@"a"]) [view selectAll:nil];
    else if ([key isEqualToString:@"c"]) [view copy:nil];
    else if ([key isEqualToString:@"x"]) [view cut:nil];
    else if ([key isEqualToString:@"v"]) [view pasteAsPlainText:nil];
    else return [super performKeyEquivalent:event];
    return YES;
}

- (void)close {
    _changed = nil;
    _onAccessibilityFocus = nil;
    _textView.delegate = nil;
    if (self.window.firstResponder == _textView) [self.window makeFirstResponder:self.superview];
    [_history removeAllActions];
    [self removeFromSuperview];
}
@end
