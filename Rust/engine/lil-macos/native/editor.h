#pragma once
#import <AppKit/AppKit.h>

// One scrollable, plain text document with its own undo history.
@interface LilEditor : NSScrollView <NSTextViewDelegate>
@property (nonatomic) BOOL managedFocus;
@property (nonatomic, copy) void (^onAccessibilityFocus)(void);
@property (nonatomic, readonly) NSTextView *textView;
- (instancetype)initWithFrame:(NSRect)frame text:(NSString *)text
                     onChange:(void (^)(NSString *))changed;
- (BOOL)replaceText:(NSString *)text;
- (void)useSystemStyle;
- (void)close;
@end
