#pragma once
#include <stddef.h>
#include <stdint.h>

enum { LilAXTab = 1, LilAXPane = 2, LilAXOption = 3 };

typedef struct {
    uint32_t kind, id;
    float x, y, width, height;
} LilAXItem;

// Publish the live tabs in bar order and the active tab's live panes.
// Rectangles are in points from the top left. Main thread only. All data
// is copied during this call. Pass NULL with count zero to remove all items.
void lil_window_accessibility(const LilAXItem *items, size_t count,
                              uint32_t active_tab, uint32_t focused_pane);
// A modal list replaces the underlying workspace until the next workspace update.
void lil_window_options(const LilAXItem *items, size_t count,
                        const char *const *labels, uint32_t selected);

#ifdef __OBJC__
#import <AppKit/AppKit.h>

@interface LilAccessibleView : NSView
- (void)updateAccessibility:(const LilAXItem *)items count:(size_t)count
                  activeTab:(uint32_t)tab focusedPane:(uint32_t)pane;
- (void)updateAccessibility:(const LilAXItem *)items count:(size_t)count
                     labels:(const char *const *)labels selected:(uint32_t)selected
                focusedPane:(uint32_t)pane;
- (BOOL)activateAccessibilityItem:(LilAXItem)item;
@end
#endif
