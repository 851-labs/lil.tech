use std::ffi::{c_int, c_void};
use std::ptr::{self, NonNull};

use lil_scene::{Color, Command, Quad, Rect, Scene};

/// A tightly packed, premultiplied BGRA8 frame with the first row at the top.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Own the command queue, compiled shaders and offscreen target across frames.
pub struct Renderer {
    handle: NonNull<c_void>,
    quads: Vec<Instance>,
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
            shape: [q.radius, q.border, 0., 0.],
        }
    }
}

unsafe extern "C" {
    fn lil_metal_create(device: *mut c_void, error: *mut u8, capacity: usize) -> *mut c_void;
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
    pub fn new() -> Result<Self, String> {
        let mut error = [0; 1024];
        // SAFETY: A null device asks for the system GPU. We own the returned reference.
        let raw = unsafe { lil_metal_create(ptr::null_mut(), error.as_mut_ptr(), error.len()) };
        Ok(Self {
            handle: NonNull::new(raw).ok_or_else(|| message(&error))?,
            quads: Vec::new(),
        })
    }

    /// Wait for the GPU and read back one frame, without creating an NSWindow.
    pub fn offscreen(&mut self, scene: &Scene, scale: f32) -> Result<Image, String> {
        let (width, height) = dimensions(scene.viewport(), scale)?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        self.quads.clear();
        for command in scene.commands() {
            match command {
                Command::Quad(q) => self.quads.push(Instance::quad(q, scene.viewport())),
                Command::Text(_) => {
                    return Err("this backend needs Core Text to draw labels".into());
                }
            }
        }
        let mut error = [0; 1024];
        // SAFETY: The backend copies the instances before returning. A null
        // drawable requests a synchronous read of exactly width * height * 4 bytes.
        let ok = unsafe {
            lil_metal_draw(
                self.handle.as_ptr(),
                ptr::null_mut(),
                width,
                height,
                scale,
                self.quads.as_ptr(),
                self.quads.len(),
                ptr::null(),
                0,
                0,
                pixels.as_mut_ptr(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if ok == 0 {
            return Err(message(&error));
        }
        Ok(Image {
            width,
            height,
            pixels,
        })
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
