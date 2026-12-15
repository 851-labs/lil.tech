//! A label has the same pixels while a pane slides, changes focus or fades.
//! Keep its coverage in one texture and put the colour and position on the quad.

use std::collections::HashMap;

use lil_scene::{Align, Rect, Text};

use crate::text::{Mask, rasterize};

#[derive(Default)]
pub(crate) struct Atlas {
    scale: f32,
    labels: HashMap<(String, u32, bool), Option<Label>>,
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    x: u32,
    row: u32,
    dirty: bool,
}

#[derive(Clone, Copy)]
struct Label {
    // The mask's location in the texture, in backing pixels.
    region: Rect,
    advance: f32,
    left: f32,
    top: f32,
}

impl Atlas {
    pub fn begin_frame(&mut self, scale: f32) {
        // A resize can visit dozens of font sizes. Reclaim old entries only
        // between frames, while no instance refers to a tile in the atlas.
        if scale != self.scale || self.pixels.len() > 4 * 1024 * 1024 || self.labels.len() > 1024 {
            *self = Self {
                scale,
                width: 1024,
                ..Self::default()
            };
        }
    }

    /// Return the destination in points and the source in texture pixels.
    pub fn place(&mut self, line: &Text, viewport: Rect) -> Result<Option<(Rect, Rect)>, String> {
        let key = (line.text.clone(), line.size.to_bits(), line.bold);
        let label = match self.labels.get(&key) {
            Some(label) => *label,
            None => {
                let label = rasterize(&line.text, line.size, line.bold, self.scale)
                    .map(|mask| self.insert(mask))
                    .transpose()?;
                self.labels.insert(key, label);
                label
            }
        };
        let Some(label) = label else { return Ok(None) };

        let scale = self.scale;
        let bounds = line.bounds.translated(-viewport.x, -viewport.y);
        let left = bounds.x * scale;
        let excess = bounds.w * scale - label.advance;
        let x = left
            + match line.align {
                Align::Left => 0.0,
                Align::Center => excess * 0.5,
                Align::Right => excess,
            };
        let y = (bounds.y + bounds.h * 0.5) * scale;
        let dest = Rect::new(
            (x + label.left).round() / scale,
            (y + label.top).round() / scale,
            label.region.w / scale,
            label.region.h / scale,
        );
        Ok(Some((dest, label.region)))
    }

    fn insert(&mut self, mask: Mask) -> Result<Label, String> {
        if mask.width > self.width {
            // Grow the stride without moving existing labels in texture coordinates.
            let width = mask.width.next_power_of_two();
            let mut pixels = vec![0; (width * self.height) as usize];
            for (src, dst) in self
                .pixels
                .chunks_exact(self.width as usize)
                .zip(pixels.chunks_exact_mut(width as usize))
            {
                dst[..src.len()].copy_from_slice(src);
            }
            self.pixels = pixels;
            self.width = width;
        }
        if self.x + mask.width > self.width {
            self.row = self.height;
            self.x = 0;
        }
        let bottom = self.row + mask.height;
        if bottom > 16_384 {
            return Err("label atlas exceeds the maximum Metal texture height".into());
        }
        self.height = self.height.max(bottom);
        self.pixels.resize((self.width * self.height) as usize, 0);
        let region = Rect::new(
            self.x as f32,
            self.row as f32,
            mask.width as f32,
            mask.height as f32,
        );
        for (y, row) in mask.pixels.chunks_exact(mask.width as usize).enumerate() {
            let offset = (self.row as usize + y) * self.width as usize + self.x as usize;
            self.pixels[offset..offset + row.len()].copy_from_slice(row);
        }
        self.x += mask.width;
        self.dirty = true;
        Ok(Label {
            region,
            advance: mask.advance,
            left: mask.left,
            top: mask.top,
        })
    }

    /// An unchanged atlas can stay on the GPU.
    pub fn upload(&self) -> (Option<&[u8]>, u32, u32) {
        (self.dirty.then_some(&self.pixels), self.width, self.height)
    }

    pub fn uploaded(&mut self) {
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(w: u32, h: u32, value: u8) -> Mask {
        Mask {
            width: w,
            height: h,
            pixels: vec![value; (w * h) as usize],
            advance: w as f32,
            left: 0.,
            top: 0.,
        }
    }

    #[test]
    fn wrapping_and_widening_keep_the_previous_rows_in_place() {
        let mut atlas = Atlas {
            width: 5,
            ..Atlas::default()
        };
        let a = atlas.insert(mask(3, 2, 1)).unwrap();
        let b = atlas.insert(mask(2, 1, 2)).unwrap();
        let c = atlas.insert(mask(6, 1, 3)).unwrap();
        assert_eq!(a.region, Rect::new(0., 0., 3., 2.));
        assert_eq!(b.region, Rect::new(3., 0., 2., 1.));
        assert_eq!(c.region, Rect::new(0., 2., 6., 1.));
        let (Some(pixels), 8, 3) = atlas.upload() else {
            panic!()
        };
        assert_eq!(&pixels[0..5], &[1, 1, 1, 2, 2]);
        assert_eq!(&pixels[8..13], &[1, 1, 1, 0, 0]);
        assert_eq!(&pixels[16..22], &[3; 6]);
        atlas.uploaded();
        assert!(atlas.upload().0.is_none());
    }
}
