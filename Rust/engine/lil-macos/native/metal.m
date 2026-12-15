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
        float2 shape [[flat]];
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
        out.stroke = premultiply(q.stroke);
        out.mask = q.mask;
        out.shape = max(q.shape.xy * view.z, 0.0f);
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

    fragment float4 fragment_main(Vertex v [[stage_in]], texture2d<float> atlas [[texture(0)]]) {
        float2 p = v.position.xy;
        float radius = v.shape.x, border = v.shape.y;
        float outer = coverage(p, v.bounds, v.clip, radius);
        float inner = outer;
        if (border > 0.0f) {
            float4 inset = v.bounds + float4(border, border, -border, -border);
            inner = min(outer, coverage(p, inset, v.clip, radius - border));
        }
        // Fill and stroke occupy disjoint areas, even at a translucent edge.
        float4 color = v.fill * inner + v.stroke * (outer - inner);
        if (all(v.mask.zw > 0.0f)) {
            constexpr sampler s(coord::pixel, address::clamp_to_edge, filter::linear);
            float2 uv = (p - v.bounds.xy) / (v.bounds.zw - v.bounds.xy);
            float2 texel = clamp(uv * v.mask.zw, 0.5f, v.mask.zw - 0.5f);
            color *= atlas.sample(s, v.mask.xy + texel).r;
        }
        return color;
    }
);
#undef MSL

@interface LilMetalRenderer : NSObject
@property(nonatomic, strong) id<MTLCommandQueue> queue;
@property(nonatomic, strong) id<MTLRenderPipelineState> pipeline;
@property(nonatomic, strong) id<MTLTexture> emptyAtlas;
@property(nonatomic, strong) id<MTLTexture> atlas;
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

int lil_metal_draw(void *handle, void *raw_drawable, uint32_t width, uint32_t height,
                   float scale, const LilMetalQuad *quads, size_t count,
                   const uint8_t *atlas, uint32_t atlas_width, uint32_t atlas_height,
                   uint8_t *bgra, char *error, size_t capacity) {
    @autoreleasepool {
        LilMetalRenderer *renderer = (__bridge LilMetalRenderer *)handle;
        id<CAMetalDrawable> drawable = (__bridge id<CAMetalDrawable>)raw_drawable;
        id<MTLDevice> device = renderer.queue.device;
        if (!device || (!drawable && !bgra) || !valid_size(width, height) ||
            !isfinite(scale) || scale <= 0 || (count && !quads) ||
            count > device.maxBufferLength / sizeof(*quads) ||
            (atlas && !valid_size(atlas_width, atlas_height))) {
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
        id<MTLTexture> mask = renderer.emptyAtlas;
        if (count) {
            instances = [device newBufferWithBytes:quads length:count * sizeof(*quads)
                                           options:MTLResourceStorageModeShared];
            if (!instances) return fail(error, capacity, @"Could not allocate the Metal quad buffer");
            if (atlas) {
                // A previous command can still be reading the last version.
                mask = texture(device, MTLPixelFormatR8Unorm, atlas_width, atlas_height,
                               MTLTextureUsageShaderRead);
                if (!mask) return fail(error, capacity, @"Could not allocate the Metal text atlas");
                [mask replaceRegion:MTLRegionMake2D(0, 0, atlas_width, atlas_height) mipmapLevel:0
                          withBytes:atlas bytesPerRow:atlas_width];
                renderer.atlas = mask;
            } else if (atlas_height) {
                mask = renderer.atlas;
                if (mask.width != atlas_width || mask.height != atlas_height)
                    return fail(error, capacity, @"No matching label atlas on GPU");
            }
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
            [encoder setFragmentTexture:mask atIndex:0];
            [encoder drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4
                      instanceCount:count];
        }
        [encoder endEncoding];
        if (drawable) {
            [command presentDrawable:drawable];
            [command commit];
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
