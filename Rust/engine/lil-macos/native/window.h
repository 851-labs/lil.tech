#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

enum {
    LilKeyDown = 1, LilMouseDown, LilMouseMoved, LilMouseDragged, LilMouseUp,
    LilCancel, LilResize, LilMotionPreference, LilCommandsReady,
    LilActivateTab, LilFocusPane, LilScroll, LilEdit, LilActivateOption,
    LilFileChanged = 15, LilActivateControl,
};
enum { LilCommand = 1, LilShift = 2, LilOption = 4, LilControl = 8 };
enum {
    LilHandled = 1, LilRedraw = 2, LilDragWindow = 4, LilCloseWindow = 8,
    LilColumnCursor = 16, LilRowCursor = 32,
};

// All coordinates are points from the top left. A move to (-1, -1) means exit.
// Both callbacks use uptime in seconds. Queued input can predate a previous
// callback. Events without a valid timestamp use their delivery time.
typedef struct {
    double time;
    uint32_t kind, key, modifiers, repeat;
    float x, y, width, height, scale;
    uint32_t reduce_motion;
    float scroll;
    uint32_t field_id; // Only for LilEdit. Identifies the editor that sent the event.
    const char *text; // Borrowed UTF-8 for LilEdit. key is a LilField action.
    size_t text_len;
} LilEvent;

// For key down, key is the unmodified UTF-16 unit, including function keys.
// For accessibility events, key is the stable ID within that kind of action.
// Return a bitmask of responses. Only a press can start a window drag.
typedef uint32_t (*LilInput)(void *context, const LilEvent *event);
// Present the borrowed BGRA8Unorm CAMetalDrawable and return true to continue.
typedef bool (*LilFrame)(void *context, double time, float width, float height,
                         float scale, void *drawable);

typedef struct {
    const char *title; // Borrowed UTF-8.
    float width, height, min_width, min_height; // Content sizes in points.
    uint32_t smoke_ms;
    bool managed_focus;
    bool standard_titlebar; // AppKit owns the title bar outside the content rect.
    bool system_editor; // Use system document colors even under a transparent title bar.
    bool defer_layout; // Input sets values and focus. The frame callback positions views.
} LilWindowOptions;

// Main thread only. Borrows context and the optional MTLDevice until return.
// Nonzero smoke_ms keeps the window hidden and bounds the run. Returns 0 on
// success, 1 on startup failure or 2 if the smoke test received no frame.
int lil_window_run(void *context, void *device, LilWindowOptions options,
                   LilInput input, LilFrame frame);

// Any thread may notify the main loop after enqueueing commands.
void lil_window_wake(void);

// Borrow UTF-8 only for this call. Interactive windows on the main thread only.
bool lil_window_copy_text(const uint8_t *text, size_t length);

// Install once on the main thread. Copies the path. NULL stops the current watch.
bool lil_window_watch(const char *path);

// A new ID mounts the field. The same ID updates geometry and, when
// managed_focus is enabled, synchronizes the model value. Zero closes it.
// Both text views accept an optional clip of four floats (x, y, w, h)
// in window points. NULL shows the entire frame.
void lil_window_field(uint32_t identifier, float x, float y, float width, float height,
                      const char *value, const char *placeholder, const float *clip);
void lil_window_set_field_style(uint32_t identifier, float r, float g, float b, float a,
                                float size, bool bold);

// One multiline editor. Reusing id and revision only updates its frame and clip.
// UTF-8 is borrowed during this call. A zero identifier closes the editor.
bool lil_window_editor(uint32_t identifier, float x, float y, float width, float height,
                       const uint8_t *text, size_t length, uint64_t revision, const float *clip);
bool lil_window_set_editor_label(const char *label);
// Both the field editor and the multiline text view can hold marked text.
bool lil_window_editor_is_composing(void);
bool lil_window_focus_editor(bool focused);
