// Move a Metal rectangle and an AppKit view together and measure their
// separation in frames presented by WindowServer. Run via presentation.sh.
#import "../native/window.m"
#import "../native/metal.h"
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#include <unistd.h>

enum { Width = 360, Height = 240, Left = 90, Right = 270, HalfHeight = 12 };
static NSView *marker;
static SCStream *stream;
static double start;
static int samples, pairs, moving, errors, worst, previous = -1, low = 2 * Height, high;

// The stream has one pixel per point. Keep half-point precision by returning
// twice the center of each solid bar. Ignore the window buttons at the top.
static int center(const uint8_t *pixels, size_t stride, int x, int channel) {
    int first = Height, last = -1;
    for (int y = 40; y < Height; ++y) {
        const uint8_t *p = pixels + stride * y + 4 * x;
        if (p[channel] > 160 && p[2 - channel] < 100 && p[3] > 200) {
            first = MIN(first, y);
            last = y;
        }
    }
    if (abs(last - first + 1 - 2 * HalfHeight) > 2) return -1;
    return first + last + 1;
}

@interface Measure : NSObject <SCStreamOutput>
@end
@implementation Measure
- (void)stream:(SCStream *)sender didOutputSampleBuffer:(CMSampleBufferRef)sample
        ofType:(SCStreamOutputType)type {
    if (type != SCStreamOutputTypeScreen) return;
    CVPixelBufferRef image = CMSampleBufferGetImageBuffer(sample);
    if (!image || CVPixelBufferGetWidth(image) != Width || CVPixelBufferGetHeight(image) != Height ||
        CVPixelBufferGetPixelFormatType(image) != kCVPixelFormatType_32BGRA ||
        CVPixelBufferLockBaseAddress(image, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return;
    const uint8_t *pixels = CVPixelBufferGetBaseAddress(image);
    size_t stride = CVPixelBufferGetBytesPerRow(image);
    int metal = center(pixels, stride, Left, 0);
    int appkit = center(pixels, stride, Right, 2);
    CVPixelBufferUnlockBaseAddress(image, kCVPixelBufferLock_ReadOnly);
    ++samples;
    if (metal < 0 || appkit < 0) return;
    ++pairs;
    if (previous >= 0 && metal != previous) ++moving;
    previous = metal;
    low = MIN(low, metal);
    high = MAX(high, metal);
    int distance = abs(metal - appkit);
    worst = MAX(worst, distance);
    if (distance > 2) ++errors;
}
@end

static Measure *measure;
static void capture(SCWindow *window) API_AVAILABLE(macos(14.4)) {
    SCContentFilter *filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:window];
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    config.width = Width;
    config.height = Height;
    config.ignoreShadowsSingleWindow = YES;
    config.includeChildWindows = NO;
    config.showsCursor = NO;
    config.capturesAudio = NO;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 150000
    if (@available(macOS 15.0, *)) config.captureMicrophone = NO;
#endif
    config.pixelFormat = kCVPixelFormatType_32BGRA;
    config.minimumFrameInterval = CMTimeMake(1, 120);
    stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:nil];
    measure = [Measure new];
    NSError *error = nil;
    if (![stream addStreamOutput:measure type:SCStreamOutputTypeScreen
              sampleHandlerQueue:dispatch_get_main_queue() error:&error]) {
        NSLog(@"Could not attach the window sampler: %@", error);
        return;
    }
    [stream startCaptureWithCompletionHandler:^(NSError *error) {
        if (error) NSLog(@"Could not sample the test window: %@", error);
    }];
}

static void prepare(NSWindow *window) {
    // Smoke mode already disables activation, shadows and mouse input. Keep
    // this window below the desktop while giving it opaque pixels to sample.
    window.level = CGWindowLevelForKey(kCGDesktopWindowLevelKey) - 1;
    window.alphaValue = 1;
    marker = [[NSView alloc] initWithFrame:NSMakeRect(Right - 40, 0, 80, 2 * HalfHeight)];
    marker.wantsLayer = YES;
    marker.layer.backgroundColor = NSColor.redColor.CGColor;
    [activeView addSubview:marker];
    CGWindowID target = (CGWindowID)window.windowNumber;
    if (@available(macOS 14.4, *)) {
        [SCShareableContent getCurrentProcessShareableContentWithCompletionHandler:
            ^(SCShareableContent *content, NSError *error) {
                for (SCWindow *candidate in content.windows) {
                    if (candidate.windowID != target || candidate.owningApplication.processID != getpid()) continue;
                    dispatch_async(dispatch_get_main_queue(), ^{ capture(candidate); });
                    return;
                }
                NSLog(@"Cannot find this process's test window: %@", error);
            }];
    }
}

static uint32_t input(void *ctx, const LilEvent *event) { return 0; }

static bool frame(void *renderer, double now, float w, float h, float scale, void *drawable) {
    if (!marker) {
        start = now;
        prepare(activeView.window);
    }
    float y = 130 + round(60 * sin(10 * (now - start))) - HalfHeight;
    [marker setFrameOrigin:NSMakePoint(Right - 40, y)];
    LilMetalQuad scene[] = {
        {.bounds={0, 0, w, h}, .clip={0, 0, w, h}, .fill={1, 1, 1, 1}},
        {.bounds={Left - 40, y, 80, 2 * HalfHeight}, .clip={0, 0, w, h}, .fill={0, 0, 1, 1}},
    };
    char error[256];
    if (!lil_metal_draw(renderer, drawable, roundf(w * scale), roundf(h * scale), scale,
                        scene, 2, NULL, 0, 0, NULL, 0, 0, NULL, error, sizeof(error))) {
        fprintf(stderr, "Metal draw failed: %s\n", error);
        exit(1);
    }
    return true;
}

int main(void) {
    @autoreleasepool {
        if (@available(macOS 14.4, *)) {
            if (!CGPreflightScreenCaptureAccess()) {
                fprintf(stderr, "SKIP: Screen Recording access is unavailable. No access requested.\n");
                return 77;
            }
        } else {
            fprintf(stderr, "SKIP: Process-only window lookup needs macOS 14.4 or later.\n");
            return 77;
        }
        char error[256];
        void *renderer = lil_metal_create(NULL, error, sizeof(error));
        if (!renderer) {
            fprintf(stderr, "Metal setup failed: %s\n", error);
            return 1;
        }
        LilWindowOptions options = {.title="lil presentation test", .width=Width, .height=Height, .smoke_ms=3100};
        int result = lil_window_run(renderer, lil_metal_device(renderer), options, input, frame);
        [stream stopCaptureWithCompletionHandler:nil];
        lil_metal_destroy(renderer);
        double span = pairs ? (high - low) * 0.5 : 0;
        printf("%d/%d paired frames, %d moves across %.1f pt, %d over 1 pt apart, worst %.1f pt\n",
               pairs, samples, moving, span, errors, worst * 0.5);
        if (result || pairs < 30 || pairs * 10 < samples * 9 || moving < 20 || span < 100) {
            fprintf(stderr, "Insufficient moving frames. Use a logged-in Mac with an awake display.\n");
            return 1;
        }
        if (errors * 100 > pairs) {
            fprintf(stderr, "AppKit and Metal were misaligned in more than 1%% of paired frames.\n");
            return 1;
        }
        return 0;
    }
}
