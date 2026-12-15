#import "metal.h"

#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>

_Static_assert(sizeof(LilMetalQuad) == 6 * 16, "Must match Metal's six float4 fields");

// Keep the runtime shader in the binary without requiring the Metal toolchain.
#define MSL(...) @"#include <metal_stdlib>\n" @#__VA_ARGS__
static NSString *const source = MSL(
    using namespace metal;

    struct Quad {
        float4 bounds, clip, fill, stroke, mask, shape;
    };

    struct Vertex {
        float4 position [[position]];
        float4 bounds [[flat]];
        float4 clip [[flat]];
        float4 fill [[flat]];
        float4 stroke [[flat]];
        float4 mask [[flat]];
        float4 shape [[flat]];
    };

    float4 premultiply(float4 c) {
        return float4(c.rgb * c.a, c.a);
    }

    vertex Vertex vertex_main(uint vertexID [[vertex_id]], uint instance [[instance_id]],
                              device const Quad *quads [[buffer(0)]],
                              constant float4 &view [[buffer(1)]]) {
        Quad q = quads[instance];
        float4 b = q.bounds * view.z;
        float4 c = q.clip * view.z;
        float2 lo = max(b.xy, c.xy);
        float2 hi = min(b.xy + b.zw, c.xy + c.zw);

        // Rasterize whole pixels. The fragment computes subpixel coverage.
        float2 corner = float2(vertexID & 1, vertexID >> 1);
        float2 p = mix(floor(lo), ceil(hi), corner);
        if (any(hi <= lo)) p = float2(0.0f);
        Vertex out;
        out.position = float4((2.0f * p / view.xy - 1.0f) * float2(1, -1), 0, 1);
        out.bounds = float4(b.xy, b.xy + b.zw);
        out.clip = float4(lo, hi);
        out.fill = premultiply(q.fill);
        out.stroke = q.mask.z > 0.0f ? q.stroke : premultiply(q.stroke);
        out.mask = q.mask;
        out.shape = float4(max(q.shape.xy * view.z, 0.0f), q.shape.z, q.shape.w * view.z);
        out.shape.x = min(out.shape.x, 0.5f * min(b.z, b.w));
        return out;
    }

    // Bounds and clip now hold two opposite corners in physical pixels.
    float coverage(float2 p, float4 b, float4 clip, float radius) {
        float2 lo = max(max(b.xy, clip.xy), p - 0.5f);
        float2 hi = min(min(b.zw, clip.zw), p + 0.5f);
        float2 size = max(hi - lo, 0.0f);
        float area = size.x * size.y;
        if (radius <= 0.0f) return area;
        float2 d = max(b.xy - p, p - b.zw) + radius;
        if (any(d <= 0.0f)) return area;
        return min(area, saturate(radius + 0.5f - length(d)));
    }

    // Distance to a round-capped segment or a rounded rectangle's edge.
    float segment(float2 p, float2 a, float2 b) {
        float2 d = b - a;
        return length(p - a - d * saturate(dot(p - a, d) / dot(d, d)));
    }

    float box(float2 p, float2 center, float2 halfSize, float radius) {
        float2 q = abs(p - center) - halfSize + radius;
        return length(max(q, 0.0f)) + min(max(q.x, q.y), 0.0f) - radius;
    }

    // Snap the outside edges of square strokes to backing pixels.
    float2 inset(float2 edge, float unit, float width) {
        if (unit < 0.5f) return edge;
        return (round(edge * unit - width * 0.5f) + width * 0.5f) / unit;
    }

    // Discriminants match lil_scene::Icon.
    enum IconKind : uint {
        File = 1, Folder = 2, Star = 3, Search = 4, ChevronRight = 5, ChevronLeft = 6
    };

    // The icon is a union of strokes in a 24-unit square. Compute coverage
    // once per pixel so a translucent stroke stays even where paths meet.
    float iconDistance(uint kind, float2 p, float unit, float width) {
        switch (kind) {
        case File: {
            float2 edge = inset(float2(4.8f, 2.4f), unit, width);
            float sheet = box(p, float2(12), 12.0f - edge, 2.0f);
            float side = unit < 0.5f ? 6.75f : round(6.75f * unit) / unit;
            float2 top = float2(24 - edge.x - side, edge.y);
            float2 crease = top + float2(0, side);
            float corner = dot(p - top, float2(0.70710678f, -0.70710678f));
            float fold = min(segment(p, top, crease), segment(p, crease, crease + float2(side, 0)));
            return min(abs(max(sheet, corner)), fold);
        }
        case Folder: {
            float2 edge = inset(float2(2.45f, 4.2f), unit, width);
            float2 halfSize = 12.0f - edge;
            float2 lip = float2(0, (unit < 0.5f ? 2.8f : round(2.8f * unit) / unit) * 0.5f);
            float back = box(p, float2(12), halfSize, 2.25f);
            float front = box(p, float2(12) + lip, halfSize - lip, 2.25f);
            float tab = (p.x - p.y - 9.0f + edge.y) * 0.70710678f;
            return abs(max(back, min(front, tab)));
        }
        case Star: {
            p.x = abs(p.x - 12);
            float2 a(0, 2), b(3.1f, 8.45f), c(10.3f, 9.4f);
            float2 d(5.05f, 14.45f), e(6.4f, 21.5f), f(0, 18.05f);
            return min(min(segment(p, a, b), segment(p, b, c)),
                       min(segment(p, c, d), min(segment(p, d, e), segment(p, e, f))));
        }
        case Search: {
            float ring = abs(length(p - 10.25f) - 7.5f);
            return min(ring, segment(p, float2(15.55f), float2(21.25f)));
        }
        case ChevronLeft:
        case ChevronRight:
            if (kind == ChevronLeft) p.x = 24 - p.x;
            p.y = abs(p.y - 12);
            return segment(p, float2(15.5f, 0), float2(8.5f, 7));
        default:
            return INFINITY;
        }
    }

    fragment float4 fragment_main(Vertex v [[stage_in]], texture2d<float> atlas [[texture(0)]],
                                  texture2d<float> colors [[texture(1)]]) {
        float2 p = v.position.xy;
        float radius = v.shape.x, border = v.shape.y;
        float outer = coverage(p, v.bounds, v.clip, radius);
        if (v.mask.z > 0.0f) {
            constexpr sampler s(coord::pixel, address::clamp_to_edge, filter::linear);
            float2 uv = (p - v.bounds.xy) / (v.bounds.zw - v.bounds.xy);
            float2 texel = clamp(uv * v.mask.zw, 0.5f, v.mask.zw - 0.5f);
            float4 text = v.fill * atlas.sample(s, v.mask.xy + texel).r;
            if (v.stroke.z > 0.0f) {
                // The label's opacity applies to both kinds of ink. Only
                // monochrome glyphs inherit its tint.
                float4 glyph = colors.sample(s, v.stroke.xy + texel);
                text = glyph * v.fill.a + text * (1.0f - glyph.a);
            }
            return text * outer;
        }
        if (v.shape.z != 0.0f) {
            float unit = (v.bounds.z - v.bounds.x) / 24.0f;
            uint kind = uint(v.shape.z);
            float distance = iconDistance(kind, (p - v.bounds.xy) / unit, unit, v.shape.w);
            float weight = kind == ChevronRight || kind == ChevronLeft ? 0.6f : 0.5f;
            return v.fill * (outer * saturate(0.5f + weight * v.shape.w - distance * unit));
        }
        float inner = outer;
        if (border > 0.0f) {
            float4 inset = v.bounds + float4(border, border, -border, -border);
            inner = min(outer, coverage(p, inset, v.clip, radius - border));
        }
        // Fill and stroke occupy disjoint areas, even at a translucent edge.
        return v.fill * inner + v.stroke * (outer - inner);
    }
);
#undef MSL

@interface LilMetalRenderer : NSObject
@property(nonatomic, strong) id<MTLCommandQueue> queue;
@property(nonatomic, strong) id<MTLRenderPipelineState> pipeline;
@property(nonatomic, strong) id<MTLTexture> emptyAtlas;
@property(nonatomic, strong) id<MTLTexture> atlas;
@property(nonatomic, strong) id<MTLTexture> colors;
@property(nonatomic, strong) id<MTLTexture> offscreen;
@end
@implementation LilMetalRenderer
@end

static int fail(char *error, size_t capacity, NSString *message) {
    if (error && capacity) snprintf(error, capacity, "%s", message.UTF8String);
    return 0;
}

// Only builds that can run on Intel Macs need managed texture storage.
// macOS 27 deprecated it in favor of shared storage on Apple silicon.
#define LIL_MANAGED_TEXTURES (TARGET_CPU_X86_64 && __MAC_OS_X_VERSION_MIN_REQUIRED < 270000)

static id<MTLTexture> texture(id<MTLDevice> device, MTLPixelFormat format,
                              uint32_t width, uint32_t height, MTLTextureUsage usage) {
    MTLTextureDescriptor *desc = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:format
                                   width:width height:height mipmapped:NO];
    desc.usage = usage;
#if LIL_MANAGED_TEXTURES
    desc.storageMode = MTLStorageModeManaged;
#else
    desc.storageMode = MTLStorageModeShared;
#endif
    return [device newTextureWithDescriptor:desc];
}

void *lil_metal_create(void *raw_device, char *error, size_t capacity) {
    @autoreleasepool {
        id<MTLDevice> device = (__bridge id<MTLDevice>)raw_device ?: MTLCreateSystemDefaultDevice();
        if (!device) {
            fail(error, capacity, @"No Metal device available");
            return NULL;
        }

        NSError *reason = nil;
        id<MTLLibrary> library = [device newLibraryWithSource:source options:nil error:&reason];
        if (!library) {
            fail(error, capacity, reason.localizedDescription ?: @"Metal shader compilation failed");
            return NULL;
        }
        MTLRenderPipelineDescriptor *desc = [MTLRenderPipelineDescriptor new];
        desc.vertexFunction = [library newFunctionWithName:@"vertex_main"];
        desc.fragmentFunction = [library newFunctionWithName:@"fragment_main"];
        MTLRenderPipelineColorAttachmentDescriptor *color = desc.colorAttachments[0];
        color.pixelFormat = MTLPixelFormatBGRA8Unorm;
        color.blendingEnabled = YES;
        color.sourceRGBBlendFactor = color.sourceAlphaBlendFactor = MTLBlendFactorOne;
        color.destinationRGBBlendFactor = color.destinationAlphaBlendFactor =
            MTLBlendFactorOneMinusSourceAlpha;

        LilMetalRenderer *renderer = [LilMetalRenderer new];
        renderer.pipeline = [device newRenderPipelineStateWithDescriptor:desc error:&reason];
        renderer.queue = [device newCommandQueue];
        renderer.emptyAtlas = texture(device, MTLPixelFormatR8Unorm, 1, 1, MTLTextureUsageShaderRead);
        if (!renderer.pipeline || !renderer.queue || !renderer.emptyAtlas) {
            fail(error, capacity, reason.localizedDescription ?: @"Could not initialize Metal renderer");
            return NULL;
        }
        uint8_t zero = 0;
        [renderer.emptyAtlas replaceRegion:MTLRegionMake2D(0, 0, 1, 1) mipmapLevel:0
                                 withBytes:&zero bytesPerRow:1];
        return (__bridge_retained void *)renderer;
    }
}

void *lil_metal_device(void *handle) {
    LilMetalRenderer *renderer = (__bridge LilMetalRenderer *)handle;
    return (__bridge void *)renderer.queue.device;
}

void lil_metal_destroy(void *renderer) {
    @autoreleasepool {
        (void)CFBridgingRelease(renderer);
    }
}

// Both dimensions of a 2D texture are limited to 16384 on Mac GPUs.
static bool valid_size(uint32_t width, uint32_t height) {
    return width && height && width <= 16384 && height <= 16384;
}

// A previous command can still be reading the last version of either atlas.
static id<MTLTexture> upload(id<MTLDevice> device, id<MTLTexture> previous, MTLPixelFormat format,
                              const uint8_t *pixels, uint32_t width, uint32_t height) {
    if (!pixels) return previous.width == width && previous.height == height ? previous : nil;
    id<MTLTexture> next = texture(device, format, width, height, MTLTextureUsageShaderRead);
    [next replaceRegion:MTLRegionMake2D(0, 0, width, height) mipmapLevel:0
              withBytes:pixels bytesPerRow:width * (format == MTLPixelFormatR8Unorm ? 1 : 4)];
    return next;
}

int lil_metal_draw(void *handle, void *raw_drawable, uint32_t width, uint32_t height,
                   float scale, const LilMetalQuad *quads, size_t count,
                   const uint8_t *atlas, uint32_t atlas_width, uint32_t atlas_height,
                   const uint8_t *color, uint32_t color_width, uint32_t color_height,
                   uint8_t *bgra, char *error, size_t capacity) {
    @autoreleasepool {
        LilMetalRenderer *renderer = (__bridge LilMetalRenderer *)handle;
        id<CAMetalDrawable> drawable = (__bridge id<CAMetalDrawable>)raw_drawable;
        id<MTLDevice> device = renderer.queue.device;
        if (!device || (!drawable && !bgra) || !valid_size(width, height) ||
            !isfinite(scale) || scale <= 0 || (count && !quads) ||
            count > device.maxBufferLength / sizeof(*quads) ||
            (atlas && !valid_size(atlas_width, atlas_height)) ||
            (color && !valid_size(color_width, color_height))) {
            return fail(error, capacity, @"Invalid Metal frame arguments");
        }

        id<MTLTexture> target;
        if (drawable) {
            target = drawable.texture;
            if (target.device != device || target.pixelFormat != MTLPixelFormatBGRA8Unorm ||
                target.width != width || target.height != height) {
                return fail(error, capacity, @"Metal drawable does not match the frame");
            }
        } else {
            if (renderer.offscreen.width != width || renderer.offscreen.height != height) {
                renderer.offscreen = texture(device, MTLPixelFormatBGRA8Unorm, width, height,
                                             MTLTextureUsageRenderTarget);
            }
            target = renderer.offscreen;
            if (!target) return fail(error, capacity, @"Could not allocate the Metal render target");
        }

        // A command buffer retains its own copies until the GPU has finished.
        id<MTLBuffer> instances = nil;
        if (count) {
            instances = [device newBufferWithBytes:quads length:count * sizeof(*quads)
                                           options:MTLResourceStorageModeShared];
            if (!instances) return fail(error, capacity, @"Could not allocate the Metal quad buffer");
            renderer.atlas = upload(device, renderer.atlas, MTLPixelFormatR8Unorm,
                                    atlas, atlas_width, atlas_height);
            renderer.colors = upload(device, renderer.colors, MTLPixelFormatRGBA8Unorm,
                                     color, color_width, color_height);
            if ((atlas_height && !renderer.atlas) || (color_height && !renderer.colors))
                return fail(error, capacity, @"Could not allocate or reuse the Metal text atlas");
        }

        MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
        pass.colorAttachments[0].texture = target;
        pass.colorAttachments[0].loadAction = MTLLoadActionClear;
        pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0);
        pass.colorAttachments[0].storeAction = MTLStoreActionStore;

        id<MTLCommandBuffer> command = [renderer.queue commandBuffer];
        id<MTLRenderCommandEncoder> encoder = [command renderCommandEncoderWithDescriptor:pass];
        if (!encoder) return fail(error, capacity, @"Could not begin the Metal render pass");
        if (count) {
            float view[4] = { width, height, scale, 0 };
            [encoder setRenderPipelineState:renderer.pipeline];
            [encoder setVertexBuffer:instances offset:0 atIndex:0];
            [encoder setVertexBytes:view length:sizeof(view) atIndex:1];
            [encoder setFragmentTexture:renderer.atlas ?: renderer.emptyAtlas atIndex:0];
            [encoder setFragmentTexture:renderer.colors ?: renderer.emptyAtlas atIndex:1];
            [encoder drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4
                      instanceCount:count];
        }
        [encoder endEncoding];
        if (drawable) {
            // presentDrawable: runs outside the main thread's transaction.
            // Wait for scheduling only. The GPU can finish after we return.
            [command commit];
            [command waitUntilScheduled];
            [drawable present];
            return 1;
        }
#if LIL_MANAGED_TEXTURES
        if (target.storageMode == MTLStorageModeManaged) {
            id<MTLBlitCommandEncoder> blit = [command blitCommandEncoder];
            if (!blit) return fail(error, capacity, @"Could not synchronize the Metal render target");
            [blit synchronizeResource:target];
            [blit endEncoding];
        }
#endif
        [command commit];
        [command waitUntilCompleted];
        if (command.status != MTLCommandBufferStatusCompleted) {
            return fail(error, capacity, command.error.localizedDescription ?: @"Metal rendering failed");
        }
        [target getBytes:bgra bytesPerRow:width * 4 fromRegion:MTLRegionMake2D(0, 0, width, height)
             mipmapLevel:0];
        return 1;
    }
}
