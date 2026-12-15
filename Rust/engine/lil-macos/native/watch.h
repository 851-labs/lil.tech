#pragma once
#import <Foundation/Foundation.h>

// Main queue only. A missing file is fine if its parent directory exists.
@interface LilFileWatch : NSObject
- (instancetype)initWithPath:(const char *)path onChange:(dispatch_block_t)changed;
- (void)invalidate;
@end
