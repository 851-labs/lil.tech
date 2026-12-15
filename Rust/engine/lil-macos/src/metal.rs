use std::ffi::{c_int, c_void};
use std::ptr::{self, NonNull};

use lil_scene::{Color, Command, Quad, Rect, Scene};

use crate::atlas::Atlas;

/// A tightly packed, premultiplied BGRA8 frame with the first row at the top.
pub struct Image {
    /// Number of pixels in a row.
    pub width: u32,
    /// Number of pixel rows.
    pub height: u32,
    /// Four bytes per pixel in blue, green, red, alpha order. The pixel at
    /// `(x, y)` starts at byte `4 * (y * width + x)` from the top left.
    pub pixels: Vec<u8>,
}

/// A Metal renderer. Reuse it across frames to avoid recompiling shaders
/// and uploading unchanged text.
pub struct Renderer {
    handle: NonNull<c_void>,
    quads: Vec<Instance>,
    atlas: Atlas,
}

/// One instance of a rectangle in native/metal.h. Clip and bounds are in points.
#[repr(C)]
struct Instance {
    bounds: [f32; 4],
    clip: [f32; 4],
    fill: [f32; 4],
    stroke: [f32; 4],
    mask: [f32; 4],
    shape: [f32; 4],
}

const _: () = assert!(size_of::<Instance>() == 96);

fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

impl Instance {
    fn quad(q: &Quad, viewport: Rect) -> Self {
        Self {
            bounds: q.bounds.translated(-viewport.x, -viewport.y).components(),
            clip: q.clip.translated(-viewport.x, -viewport.y).components(),
            fill: rgba(q.fill),
            stroke: rgba(q.stroke),
            mask: [0.; 4],
            shape: match q.icon {
                Some(icon) => [0., 0., icon as u8 as f32, (q.bounds.w / 12.).max(1.3)],
                None => [q.radius, q.border, 0., 0.],
            },
        }
    }
}

unsafe extern "C" {
    fn lil_metal_create(device: *mut c_void, error: *mut u8, capacity: usize) -> *mut c_void;
    fn lil_metal_device(renderer: *mut c_void) -> *mut c_void;
    fn lil_metal_destroy(renderer: *mut c_void);
    fn lil_metal_draw(
        renderer: *mut c_void,
        drawable: *mut c_void,
        width: u32,
        height: u32,
        scale: f32,
        quads: *const Instance,
        count: usize,
        atlas: *const u8,
        atlas_width: u32,
        atlas_height: u32,
        color: *const u8,
        color_width: u32,
        color_height: u32,
        bgra: *mut u8,
        error: *mut u8,
        capacity: usize,
    ) -> c_int;
}

fn message(error: &[u8]) -> String {
    let end = error.iter().position(|&b| b == 0).unwrap_or(error.len());
    String::from_utf8_lossy(&error[..end]).into_owned()
}

impl Renderer {
    /// Create a renderer on the system's default Metal device.
    ///
    /// # Errors
    ///
    /// Returns an error if no device is available or Metal cannot compile
    /// the shaders or allocate the resources needed to draw.
    pub fn new() -> Result<Self, String> {
        let mut error = [0; 1024];
        // SAFETY: A null device asks for the system GPU. We own the returned reference.
        let raw = unsafe { lil_metal_create(ptr::null_mut(), error.as_mut_ptr(), error.len()) };
        Ok(Self {
            handle: NonNull::new(raw).ok_or_else(|| message(&error))?,
            quads: Vec::new(),
            atlas: Atlas::default(),
        })
    }

    /// Draw the scene over transparent black and wait for the GPU to return
    /// the pixels. This works without a window.
    ///
    /// `scale` is the number of pixels per point. Each viewport dimension is
    /// multiplied by `scale` and rounded to the nearest whole pixel.
    ///
    /// # Errors
    ///
    /// Returns an error if `scale` is nonpositive or nonfinite, if either
    /// rounded dimension is outside `1..=16_384` pixels, or if the renderer
    /// cannot prepare or draw the frame.
    pub fn offscreen(&mut self, scene: &Scene, scale: f32) -> Result<Image, String> {
        let (width, height) = dimensions(scene.viewport(), scale)?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        // SAFETY: The buffer holds all pixels in the checked viewport.
        unsafe {
            self.draw(
                scene,
                scale,
                (width, height),
                ptr::null_mut(),
                pixels.as_mut_ptr(),
            )?
        };
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    pub(crate) fn device(&self) -> *mut c_void {
        // SAFETY: The queue retains this device for the renderer's lifetime.
        unsafe { lil_metal_device(self.handle.as_ptr()) }
    }

    /// The drawable must be a live CAMetalDrawable on our device.
    pub(crate) unsafe fn present(
        &mut self,
        scene: &Scene,
        scale: f32,
        drawable: NonNull<c_void>,
    ) -> Result<(), String> {
        let size = dimensions(scene.viewport(), scale)?;
        // SAFETY: The caller borrows the drawable until submission. No CPU readback.
        unsafe { self.draw(scene, scale, size, drawable.as_ptr(), ptr::null_mut()) }
    }

    // Pass either a borrowed drawable or a buffer of width * height * 4 bytes.
    unsafe fn draw(
        &mut self,
        scene: &Scene,
        scale: f32,
        (width, height): (u32, u32),
        drawable: *mut c_void,
        pixels: *mut u8,
    ) -> Result<(), String> {
        let viewport = scene.viewport();
        self.atlas.begin_frame(scale);
        self.quads.clear();
        for command in scene.commands() {
            match command {
                Command::Quad(q) => self.quads.push(Instance::quad(q, viewport)),
                Command::Symbol { symbol, slot } => {
                    let mut instance = Instance::quad(slot, viewport);
                    if let Some(tile) = self.atlas.symbol(symbol, slot.bounds.w)? {
                        instance.mask = tile.components();
                        instance.shape = [0.; 4];
                    } else if slot.icon.is_none() {
                        continue;
                    }
                    self.quads.push(instance);
                }
                Command::Text(text) => {
                    if let Some(tile) = self.atlas.place(text, viewport)? {
                        self.quads.push(Instance {
                            bounds: tile.bounds.components(),
                            clip: text.clip.translated(-viewport.x, -viewport.y).components(),
                            fill: rgba(text.color),
                            // Text uses the stroke slot for its optional color tile.
                            stroke: tile.color.components(),
                            shape: [0.; 4],
                            mask: tile.mask.components(),
                        });
                    }
                }
            }
        }
        let (atlas, stride, rows) = self.atlas.coverage.upload();
        let (color, color_width, color_height) = self.atlas.color.upload();
        let mut error = [0; 1024];
        // SAFETY: The backend copies instances and mask pixels before returning. A null
        // drawable requests a synchronous read of exactly width * height * 4 bytes.
        let ok = unsafe {
            lil_metal_draw(
                self.handle.as_ptr(),
                drawable,
                width,
                height,
                scale,
                self.quads.as_ptr(),
                self.quads.len(),
                atlas.map_or(ptr::null(), |pixels| pixels.as_ptr()),
                stride,
                rows,
                color.map_or(ptr::null(), |pixels| pixels.as_ptr()),
                color_width,
                color_height,
                pixels,
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if ok == 0 {
            return Err(message(&error));
        }
        if !self.quads.is_empty() {
            self.atlas.uploaded();
        }
        Ok(())
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // SAFETY: We own exactly one reference and never expose or copy it.
        unsafe { lil_metal_destroy(self.handle.as_ptr()) }
    }
}

fn dimensions(viewport: Rect, scale: f32) -> Result<(u32, u32), String> {
    let width = (viewport.w * scale).round();
    let height = (viewport.h * scale).round();
    let supported = 1.0..=16_384.0;
    if scale > 0.0 && supported.contains(&width) && supported.contains(&height) {
        Ok((width as u32, height as u32))
    } else {
        Err(format!(
            "invalid Metal target of {width} × {height} pixels at scale {scale}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bgra(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * image.width + x) * 4) as usize;
        image.pixels[offset..offset + 4].try_into().unwrap()
    }

    #[test]
    fn draw_a_clipped_rounded_rect_at_both_scales_and_clear_on_reuse() {
        let mut renderer = Renderer::new().unwrap();
        let viewport = Rect::new(10., 20., 31., 27.);
        let mut scene = Scene::new(viewport);
        scene.rect(viewport, Color::rgb(0x102030));
        scene.with_clip(Rect::new(10., 20., 20., 27.), |scene| {
            scene.quad(
                Rect::new(12., 24., 24., 20.),
                Color::rgb(0xfedcba),
                6.,
                2.,
                Color::rgb(0xabcdef),
            );
        });
        for factor in [1, 2] {
            let frame = renderer.offscreen(&scene, factor as f32).unwrap();
            assert_eq!((frame.width, frame.height), (31 * factor, 27 * factor));
            let at = |x: u32, y: u32| bgra(&frame, x * factor, y * factor);
            assert_eq!(at(2, 4), [0x30, 0x20, 0x10, 255]); // rounded corner
            assert_eq!(at(12, 4), [0xef, 0xcd, 0xab, 255]); // border
            assert_eq!(at(19, 12), [0xba, 0xdc, 0xfe, 255]);
            assert_eq!(at(20, 12), [0x30, 0x20, 0x10, 255]); // clip
            let clear = renderer
                .offscreen(&Scene::new(viewport), factor as f32)
                .unwrap();
            assert!(clear.pixels.iter().all(|&v| v == 0));
        }
    }

    #[test]
    fn text_stays_aligned_when_reused_clipped_and_scaled() {
        use lil_scene::Align;
        let mut renderer = Renderer::new().unwrap();
        let view = Rect::new(10., 4., 120., 32.);
        let make = |bounds: Rect, color, align| {
            let mut scene = Scene::new(view);
            scene.with_clip(bounds, |scene| {
                scene.text(view, "Hello", 18., color, false, align)
            });
            scene
        };
        for scale in [1., 2., 1.] {
            let centered = make(view, Color::rgb(0xffffff), Align::Center);
            let first = renderer.offscreen(&centered, scale).unwrap();
            assert!(first.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 150));
            assert_eq!(
                first.pixels,
                renderer.offscreen(&centered, scale).unwrap().pixels
            );
            let half = make(Rect { w: 60., ..view }, Color::rgb(0xff0000), Align::Center);
            let red = renderer.offscreen(&half, scale).unwrap();
            for y in 0..red.height {
                for x in 0..red.width {
                    let alpha = if x < red.width / 2 {
                        bgra(&first, x, y)[3]
                    } else {
                        0
                    };
                    assert_eq!(bgra(&red, x, y), [0, 0, alpha, alpha]);
                }
            }
            for (align, on_left) in [(Align::Left, true), (Align::Right, false)] {
                let shifted = make(view, Color::rgb(0xffffff), align);
                let image = renderer.offscreen(&shifted, scale).unwrap();
                let mut ink = 0;
                for (i, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
                    if pixel[3] > 0 {
                        assert_eq!(i as u32 % image.width < image.width / 2, on_left);
                        ink += 1;
                    }
                }
                assert!(ink > 0);
            }
        }
    }

    #[test]
    fn translucent_rectangles_blend_in_submission_order() {
        let viewport = Rect::new(0., 0., 10., 10.);
        let mut scene = Scene::new(viewport);
        scene.rect(viewport, Color::rgb(0xff0000).opacity(0.5));
        scene.rect(viewport, Color::rgb(0x0000ff).opacity(0.5));
        let image = Renderer::new().unwrap().offscreen(&scene, 1.).unwrap();
        let [b, g, r, a] = bgra(&image, 0, 0);
        assert!(b.abs_diff(128) <= 1 && g == 0 && r.abs_diff(64) <= 1 && a.abs_diff(192) <= 1);
    }

    #[test]
    fn invalid_dimensions_fail_before_allocating_an_image() {
        let view = Rect::new(0., 0., 1024., 512.);
        for scale in [f32::NAN, f32::INFINITY, 0., -1., 100.] {
            assert!(dimensions(view, scale).is_err());
        }
    }
}
