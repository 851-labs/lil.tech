#pragma once
#import <AppKit/AppKit.h>

enum {
    LilFieldChanged = 1, LilFieldSubmit, LilFieldCancel, LilFieldUp, LilFieldDown,
};

// Called synchronously on the main thread. Copy utf8 before returning.
typedef void (*LilFieldCallback)(void *context, uint32_t kind, const char *utf8);

// Shared by the transient text field and the mounted search field.
BOOL LilFieldKeyEquivalent(NSTextField *field, NSEvent *event);
BOOL LilReplaceFieldText(NSTextView *editor, NSString *text);

@interface LilField : NSTextField <NSTextFieldDelegate>
@property (nonatomic) BOOL managedFocus;
// Optional host navigation after the input method has handled the key.
@property (nonatomic, copy) BOOL (^onTab)(BOOL reverse);
- (instancetype)initWithContext:(void *)context callback:(LilFieldCallback)callback;
// Text and placeholder are initial values. Use setFrame: for subsequent layout.
- (void)showIn:(NSView *)host frame:(NSRect)frame text:(NSString *)text
   placeholder:(NSString *)placeholder;
// Keep the canvas style while the transparent field editor has focus.
- (void)applyTextColor:(NSColor *)color size:(CGFloat)size bold:(BOOL)bold;
// Apply a model change without echoing it. Never interrupt marked text.
- (void)syncText:(NSString *)text;
- (void)close;
@end
