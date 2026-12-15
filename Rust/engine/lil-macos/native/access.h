#pragma once
#include <stddef.h>
#include <stdint.h>

enum {
    LilAXTab = 1, LilAXPane, LilAXOption, LilAXRow, LilAXButton, LilAXText,
    LilAXToggle, LilAXChoice, LilAXField,
};
// Standalone snapshots may combine kind with these state bits.
enum { LilAXChecked = 1 << 8, LilAXDisabled = 1 << 9 };

typedef struct {
    uint32_t kind, id;
    float x, y, width, height;
} LilAXItem;

// Live tabs, panes and their controls. If present, labels contains count
// entries with NULL for tabs and panes. Zero means no selected row.
// Rectangles are in points from the top left. Main thread only. All data
// is copied during this call. Pass NULL with count zero to remove all items.
void lil_window_accessibility(const LilAXItem *items, size_t count,
                              uint32_t active_tab, uint32_t focused_pane,
                              const char *const *labels, uint32_t selected_row);
// Standalone controls in reading order. IDs must be unique and nonzero.
// If present, values has count entries with NULL for everything except fields.
void lil_window_view_accessibility(const LilAXItem *items, size_t count,
                                   const char *const *labels, const char *const *values,
                                   uint32_t focused);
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
                focusedPane:(uint32_t)pane selectedRow:(uint32_t)row modal:(BOOL)modal;
- (void)updateViewAccessibility:(const LilAXItem *)items count:(size_t)count
                         labels:(const char *const *)labels focused:(uint32_t)focused;
- (void)updateViewAccessibility:(const LilAXItem *)items count:(size_t)count
                         labels:(const char *const *)labels values:(const char *const *)values
                        focused:(uint32_t)focused;
- (BOOL)activateAccessibilityItem:(LilAXItem)item;
@end
#endif
