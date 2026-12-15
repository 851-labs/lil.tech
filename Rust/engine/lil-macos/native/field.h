#pragma once
#import <AppKit/AppKit.h>

enum {
    LilFieldChanged = 1, LilFieldSubmit, LilFieldCancel, LilFieldUp, LilFieldDown,
};

// Called synchronously on the main thread. Copy utf8 before returning.
typedef void (*LilFieldCallback)(void *context, uint32_t kind, const char *utf8);

@interface LilField : NSTextField <NSTextFieldDelegate>
- (instancetype)initWithContext:(void *)context callback:(LilFieldCallback)callback;
// Text and placeholder are initial values. Use setFrame: for subsequent layout.
- (void)showIn:(NSView *)host frame:(NSRect)frame text:(NSString *)text
   placeholder:(NSString *)placeholder;
- (void)close;
@end
