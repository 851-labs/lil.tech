//! A label has the same pixels while a pane slides, changes focus or fades.
//! Cache the tintable coverage and any intrinsic colors separately.

use std::collections::HashMap;

use lil_scene::{Align, Rect, Symbol, SymbolWeight, Text, TextOverflow};
use std::borrow::Cow;

use crate::text::{Font, Mask, rasterize, truncate};

#[derive(Default)]
pub(crate) struct Atlas {
    scale: f32,
    labels: HashMap<LabelKey, Option<Label>>,
    symbols: HashMap<(Cow<'static, str>, SymbolWeight, u32), Option<Rect>>,
    pub coverage: Page<1>,
    pub color: Page<4>,
}

#[derive(Hash, PartialEq, Eq)]
struct LabelKey {
    text: String,
    size_bits: u32,
    font: Font,
    // A clipped label can reuse its mask at every width.
    fit_width_bits: Option<u32>,
}

#[derive(Default)]
pub(crate) struct Page<const CHANNELS: u32> {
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
    color: Rect,
    advance: f32,
    left: f32,
    top: f32,
}

pub(crate) struct Placement {
    pub bounds: Rect,
    pub mask: Rect,
    pub color: Rect,
}

impl Atlas {
    pub fn begin_frame(&mut self, scale: f32) {
        // A resize can visit dozens of font sizes. Reclaim old entries only
        // between frames, while no instance refers to a tile in the atlas.
        if scale != self.scale
            || self.coverage.pixels.len() > 4 * 1024 * 1024
            || self.color.pixels.len() > 16 * 1024 * 1024
            || self.labels.len() + self.symbols.len() > 1024
        {
            *self = Self {
                scale,
                coverage: Page {
                    width: 1024,
                    ..Page::default()
                },
                color: Page {
                    width: 256,
                    ..Page::default()
                },
                ..Self::default()
            };
        }
    }

    /// Return the destination in points and the source in texture pixels.
    pub fn place(&mut self, line: &Text, viewport: Rect) -> Result<Option<Placement>, String> {
        let key = LabelKey {
            text: line.text.clone(),
            size_bits: line.size.to_bits(),
            font: if line.monospace {
                Font::Monospace(line.bold)
            } else {
                Font::System(line.bold)
            },
            fit_width_bits: (line.overflow == TextOverflow::Ellipsis)
                .then(|| line.bounds.w.to_bits()),
        };
        let label = match self.labels.get(&key) {
            Some(label) => *label,
            None => {
                let fitted;
                let text = match line.overflow {
                    TextOverflow::Clip => &line.text,
                    TextOverflow::Ellipsis => {
                        fitted = truncate::fit(&line.text, line.bounds.w, line.size, key.font)
                            .ok_or("could not fit text to the requested width")?;
                        &fitted
                    }
                };
                let label = rasterize(text, line.size, key.font, self.scale)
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
        Ok(Some(Placement {
            bounds: dest,
            mask: label.region,
            color: label.color,
        }))
    }

    /// Reuse glyph coverage when only its color, position or clip changes.
    pub fn symbol(&mut self, symbol: &Symbol, size: f32) -> Result<Option<Rect>, String> {
        let key = (symbol.name.clone(), symbol.weight, size.to_bits());
        if let Some(tile) = self.symbols.get(&key) {
            return Ok(*tile);
        }
        let tile = crate::symbols::rasterize(&symbol.name, symbol.weight, size, self.scale)
            .map(|m| self.coverage.insert(m.width, m.height, &m.pixels))
            .transpose()?;
        self.symbols.insert(key, tile);
        Ok(tile)
    }

    fn insert(&mut self, mask: Mask) -> Result<Label, String> {
        let region = self
            .coverage
            .insert(mask.width, mask.height, &mask.pixels)?;
        let color = match &mask.color {
            Some(rgba) => self.color.insert(mask.width, mask.height, rgba)?,
            None => Rect::default(),
        };
        Ok(Label {
            region,
            color,
            advance: mask.advance,
            left: mask.left,
            top: mask.top,
        })
    }

    pub fn uploaded(&mut self) {
        self.coverage.dirty = false;
        self.color.dirty = false;
    }
}

impl<const CHANNELS: u32> Page<CHANNELS> {
    fn insert(&mut self, w: u32, h: u32, pixels: &[u8]) -> Result<Rect, String> {
        if w > self.width {
            // Grow the stride without moving existing labels in texture coordinates.
            let width = w.next_power_of_two();
            let mut pixels = vec![0; (width * self.height * CHANNELS) as usize];
            for (src, dst) in self
                .pixels
                .chunks_exact((self.width * CHANNELS) as usize)
                .zip(pixels.chunks_exact_mut((width * CHANNELS) as usize))
            {
                dst[..src.len()].copy_from_slice(src);
            }
            self.pixels = pixels;
            self.width = width;
        }
        if self.x + w > self.width {
            self.row = self.height;
            self.x = 0;
        }
        let bottom = self.row + h;
        if bottom > 16_384 {
            return Err("label atlas exceeds the maximum Metal texture height".into());
        }
        self.height = self.height.max(bottom);
        self.pixels
            .resize((self.width * self.height * CHANNELS) as usize, 0);
        let region = Rect::new(self.x as f32, self.row as f32, w as f32, h as f32);
        for (y, row) in pixels.chunks_exact((w * CHANNELS) as usize).enumerate() {
            let offset = ((self.row as usize + y) * self.width as usize + self.x as usize)
                * CHANNELS as usize;
            self.pixels[offset..offset + row.len()].copy_from_slice(row);
        }
        self.x += w;
        self.dirty = true;
        Ok(region)
    }

    /// An unchanged atlas can stay on the GPU.
    pub fn upload(&self) -> (Option<&[u8]>, u32, u32) {
        (self.dirty.then_some(&self.pixels), self.width, self.height)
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
            color: None,
            advance: w as f32,
            left: 0.,
            top: 0.,
        }
    }

    #[test]
    fn a_label_has_a_separate_cached_mask_for_each_font() {
        use lil_scene::{Color, Command, Scene};

        let view = Rect::new(0., 0., 160., 40.);
        let mut scene = Scene::new(view);
        let ink = Color::rgb(0);
        scene.text(view, "impl", 14., ink, false, Align::Left);
        scene.text(view, "impl", 14., ink, true, Align::Left);
        scene.monospace(view, "impl", 14., ink, Align::Left);
        let [
            Command::Text(plain),
            Command::Text(bold),
            Command::Text(code),
        ] = scene.commands()
        else {
            panic!("expected three labels");
        };
        let mut atlas = Atlas::default();
        atlas.begin_frame(2.);
        let tiles = |atlas: &mut Atlas| {
            [plain, bold, code].map(|line| atlas.place(line, view).unwrap().unwrap().mask)
        };
        let [a, b, c] = tiles(&mut atlas);
        assert!(a != b && b != c && a != c);
        atlas.uploaded();
        atlas.begin_frame(2.);
        assert_eq!(tiles(&mut atlas), [a, b, c]);
        assert!(atlas.coverage.upload().0.is_none());
    }

    #[test]
    fn only_color_runs_need_rgba_and_tinting_reuses_both_pages() {
        let mut atlas = Atlas::default();
        atlas.begin_frame(2.);
        let view = Rect::new(0., 0., 160., 40.);
        let mut line = Text {
            bounds: view,
            clip: view,
            text: "旅 ❤︎".into(),
            size: 16.,
            bold: false,
            monospace: false,
            color: lil_scene::Color::rgb(0xffffff),
            align: Align::Left,
            overflow: TextOverflow::Clip,
        };
        let plain = atlas.place(&line, view).unwrap().unwrap();
        assert_eq!(plain.color, Rect::default());
        assert_eq!(atlas.color.upload().2, 0);

        line.text.push_str(" ❤️ 👩🏽‍💻");
        let mixed = atlas.place(&line, view).unwrap().unwrap();
        assert!(mixed.color.w > 0. && atlas.color.upload().0.is_some());
        atlas.uploaded();
        line.color = lil_scene::Color::rgb(0xff0000).opacity(0.5);
        let cached = atlas.place(&line, view).unwrap().unwrap();
        assert_eq!((cached.mask, cached.color), (mixed.mask, mixed.color));
        assert!(atlas.coverage.upload().0.is_none() && atlas.color.upload().0.is_none());
    }

    #[test]
    fn wrapping_and_widening_keep_the_previous_rows_in_place() {
        let mut atlas = Atlas {
            coverage: Page {
                width: 5,
                ..Page::default()
            },
            ..Atlas::default()
        };
        let a = atlas.insert(mask(3, 2, 1)).unwrap();
        let b = atlas.insert(mask(2, 1, 2)).unwrap();
        let c = atlas.insert(mask(6, 1, 3)).unwrap();
        assert_eq!(a.region, Rect::new(0., 0., 3., 2.));
        assert_eq!(b.region, Rect::new(3., 0., 2., 1.));
        assert_eq!(c.region, Rect::new(0., 2., 6., 1.));
        let (Some(pixels), 8, 3) = atlas.coverage.upload() else {
            panic!()
        };
        assert_eq!(&pixels[0..5], &[1, 1, 1, 2, 2]);
        assert_eq!(&pixels[8..13], &[1, 1, 1, 0, 0]);
        assert_eq!(&pixels[16..22], &[3; 6]);
        atlas.uploaded();
        assert!(atlas.coverage.upload().0.is_none());
    }
}
