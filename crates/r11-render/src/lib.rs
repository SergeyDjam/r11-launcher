//! Software compositor and the reference graphical effects.
//!
//! The reference `shadowblur` implementation (Ofi Labs X2 / ROSALab) is
//! ported for pixel parity: three-step sliding-window box blur applied
//! horizontally and vertically, radius capped at 128, then colorized with
//! SourceIn composition.

#![forbid(unsafe_code)]

/// Straight-alpha RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// RGBA8 image, row-major, straight alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// RGBA bytes, 4 per pixel.
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        Self {
            width,
            height,
            pixels: vec![0; len],
        }
    }

    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        if pixels.len() == (width as usize) * (height as usize) * 4 {
            Some(Self {
                width,
                height,
                pixels,
            })
        } else {
            None
        }
    }

    pub fn pixel(&self, x: u32, y: u32) -> Color {
        if x >= self.width || y >= self.height {
            return Color::TRANSPARENT;
        }
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        Color {
            r: self.pixels[i],
            g: self.pixels[i + 1],
            b: self.pixels[i + 2],
            a: self.pixels[i + 3],
        }
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, c: Color) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        self.pixels[i] = c.r;
        self.pixels[i + 1] = c.g;
        self.pixels[i + 2] = c.b;
        self.pixels[i + 3] = c.a;
    }

    /// Source-over blend one pixel.
    pub fn blend_pixel(&mut self, x: u32, y: u32, src: Color) {
        if x >= self.width || y >= self.height || src.a == 0 {
            return;
        }
        let dst = self.pixel(x, y);
        let out = blend_colors(dst, src);
        self.set_pixel(x, y, out);
    }

    pub fn fill(&mut self, c: Color) {
        for y in 0..self.height {
            for x in 0..self.width {
                self.set_pixel(x, y, c);
            }
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_pixel(px as u32, py as u32, c);
            }
        }
    }

    /// Anti-aliased rounded rectangle using a signed distance field.
    pub fn draw_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, c: Color) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        let r = radius.max(0.0).min(w as f32 / 2.0).min(h as f32 / 2.0);
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        let cx = x as f32 + w as f32 / 2.0;
        let cy = y as f32 + h as f32 / 2.0;
        let hx = w as f32 / 2.0 - r;
        let hy = h as f32 / 2.0 - r;
        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5 - cx;
                let fy = py as f32 + 0.5 - cy;
                let qx = fx.abs() - hx;
                let qy = fy.abs() - hy;
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let inside = qx.max(qy).min(0.0);
                let dist = outside + inside - r;
                let coverage = (0.5 - dist).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    let alpha = (c.a as f32 * coverage).round() as u8;
                    self.blend_pixel(px as u32, py as u32, Color { a: alpha, ..c });
                }
            }
        }
    }

    /// Multiply alpha channel by `opacity` in [0, 1].
    pub fn with_opacity(&self, opacity: f32) -> Image {
        let factor = opacity.clamp(0.0, 1.0);
        let mut out = self.clone();
        for i in (3..out.pixels.len()).step_by(4) {
            out.pixels[i] = (out.pixels[i] as f32 * factor).round() as u8;
        }
        out
    }

    /// Copy `src` over this image at signed offset (source-over).
    pub fn composite(&mut self, src: &Image, dx: i32, dy: i32) {
        for sy in 0..src.height {
            let ty = dy + sy as i32;
            if ty < 0 || ty >= self.height as i32 {
                continue;
            }
            for sx in 0..src.width {
                let tx = dx + sx as i32;
                if tx < 0 || tx >= self.width as i32 {
                    continue;
                }
                let c = src.pixel(sx, sy);
                if c.a != 0 {
                    self.blend_pixel(tx as u32, ty as u32, c);
                }
            }
        }
    }

    /// Convert to BGRA bytes for an X11 ZPixmap (LSB-first 32-bit depth).
    pub fn to_bgra(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len());
        for i in (0..self.pixels.len()).step_by(4) {
            out.push(self.pixels[i + 2]);
            out.push(self.pixels[i + 1]);
            out.push(self.pixels[i]);
            out.push(255);
        }
        out
    }
}

/// Straight-alpha source-over compositing.
pub fn blend_colors(dst: Color, src: Color) -> Color {
    if src.a == 255 || dst.a == 0 {
        return src;
    }
    if src.a == 0 {
        return dst;
    }
    let sa = src.a as u64;
    let da = dst.a as u64;
    let out_a = sa + (da * (255 - sa) + 127) / 255;
    if out_a == 0 {
        return Color::TRANSPARENT;
    }
    let blend = |sc: u8, dc: u8| -> u8 {
        let num = (sc as u64) * sa * 255 + (dc as u64) * da * (255 - sa);
        ((num + (out_a * 255) / 2) / (out_a * 255)).min(255) as u8
    };
    Color {
        r: blend(src.r, dst.r),
        g: blend(src.g, dst.g),
        b: blend(src.b, dst.b),
        a: out_a as u8,
    }
}

/// One horizontal 1D box blur pass with asymmetric sides on one row.
fn box_pass_line(row: &mut [u8], side1: usize, side2: usize) {
    let n = row.len();
    if n == 0 {
        return;
    }
    let first = row[0];
    let last = row[n - 1];
    let mut out = vec![0u8; n];
    let mut sum: u32 = (side1 as u32) * (first as u32) + first as u32;
    let limit = n.min(side2 + 1);
    for &v in row.iter().take(limit).skip(1) {
        sum += v as u32;
    }
    if limit <= side2 {
        sum += (side2 - limit + 1) as u32 * last as u32;
    }
    let count = (side1 + 1 + side2) as u32;
    let mut ofs = 1 + side2;
    let mut left = 0usize;
    let mut i = 0usize;
    // First part: window extends before the row start.
    let limit1 = side1.min(n);
    while i < limit1 {
        out[i] = (sum / count) as u8;
        let next = if ofs < n { row[ofs] } else { last };
        sum = sum + next as u32 - first as u32;
        ofs += 1;
        i += 1;
    }
    // Middle part: full window inside the row.
    while ofs < n && i < n {
        out[i] = (sum / count) as u8;
        sum = sum + row[ofs] as u32 - row[left] as u32;
        left += 1;
        ofs += 1;
        i += 1;
    }
    // Tail part: window extends beyond the row end.
    while i < n {
        out[i] = (sum / count) as u8;
        sum = sum + last as u32 - row[left] as u32;
        left += 1;
        i += 1;
    }
    row.copy_from_slice(&out);
}

fn blur_alpha_horizontal(alpha: &mut [u8], width: usize, height: usize, dmin: usize, dmax: usize) {
    let mut line = vec![0u8; width];
    for y in 0..height {
        for x in 0..width {
            line[x] = alpha[y * width + x];
        }
        box_pass_line(&mut line, dmin, dmax);
        box_pass_line(&mut line, dmax, dmin);
        box_pass_line(&mut line, dmax, dmax);
        for x in 0..width {
            alpha[y * width + x] = line[x];
        }
    }
}

fn blur_alpha_vertical(alpha: &mut [u8], width: usize, height: usize, dmin: usize, dmax: usize) {
    let mut line = vec![0u8; height];
    for x in 0..width {
        for y in 0..height {
            line[y] = alpha[y * width + x];
        }
        box_pass_line(&mut line, dmin, dmax);
        box_pass_line(&mut line, dmax, dmin);
        box_pass_line(&mut line, dmax, dmax);
        for y in 0..height {
            alpha[y * width + x] = line[y];
        }
    }
}

/// Reference `shadowBlur`: 3-step box blur horizontally and vertically,
/// radius capped at 128, then the result is colorized with SourceIn
/// composition (the blurred alpha masks the shadow color).
pub fn shadow_blur(image: &mut Image, radius: i32, shadow_color: Color) {
    let radius = radius.clamp(0, 128);
    let dmax = radius >> 1;
    let dmin = (dmax - 1 + (radius & 1)).max(0);
    let width = image.width as usize;
    let height = image.height as usize;
    if width == 0 || height == 0 {
        return;
    }
    let mut alpha = vec![0u8; width * height];
    for y in 0..height {
        for x in 0..width {
            alpha[y * width + x] = image.pixel(x as u32, y as u32).a;
        }
    }
    blur_alpha_horizontal(&mut alpha, width, height, dmin as usize, dmax as usize);
    blur_alpha_vertical(&mut alpha, width, height, dmin as usize, dmax as usize);
    for y in 0..height {
        for x in 0..width {
            let a = alpha[y * width + x];
            let out_a = ((shadow_color.a as u32) * (a as u32) + 127) / 255;
            image.set_pixel(
                x as u32,
                y as u32,
                Color {
                    r: shadow_color.r,
                    g: shadow_color.g,
                    b: shadow_color.b,
                    a: out_a as u8,
                },
            );
        }
    }
}

/// Apply an anti-aliased rounded-rectangle alpha mask (reference
/// `PreviewProvider::getRoundedImage`, radius 3/5).
pub fn round_corners(image: &mut Image, radius: f32) {
    let w = image.width as f32;
    let h = image.height as f32;
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return;
    }
    for y in 0..image.height {
        for x in 0..image.width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = if px < r {
                r - px
            } else if px > w - r {
                px - (w - r)
            } else {
                0.0
            };
            let dy = if py < r {
                r - py
            } else if py > h - r {
                py - (h - r)
            } else {
                0.0
            };
            let dist = (dx * dx + dy * dy).sqrt();
            let coverage = (r + 0.5 - dist).clamp(0.0, 1.0);
            if coverage < 0.999 {
                let c = image.pixel(x, y);
                let a = (c.a as f32 * coverage).round() as u8;
                image.set_pixel(x, y, Color::rgba(c.r, c.g, c.b, a));
            }
        }
    }
}

/// Reference `drawShadowToPixmap`: translucent canvas padded by
/// `blurRadius + imageExtension`, source shifted by `(xOffset, yOffset)`,
/// blurred into a shadow, then the source is drawn on top.
pub fn draw_shadow_to_pixmap(
    src: &Image,
    blur_radius: i32,
    color: Color,
    x_offset: i32,
    y_offset: i32,
) -> Image {
    let blur_radius = blur_radius.clamp(0, 128);
    let extension = 2 + blur_radius / 10;
    let pad = blur_radius + extension;
    let extra_w = 2 * pad + x_offset;
    let extra_h = 2 * pad + y_offset;
    let out_w = (src.width as i32 + extra_w).max(0) as u32;
    let out_h = (src.height as i32 + extra_h).max(0) as u32;
    let mut canvas = Image::new(out_w, out_h);
    canvas.composite(src, pad + x_offset, pad + y_offset);
    shadow_blur(&mut canvas, blur_radius, color);
    canvas.composite(src, pad, pad);
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_blend_source_over() {
        let out = blend_colors(Color::rgba(0, 0, 0, 0), Color::rgba(255, 0, 0, 128));
        assert_eq!(out.a, 128);
        assert!(out.r > 240);
        let out = blend_colors(Color::rgba(0, 0, 255, 255), Color::rgba(255, 0, 0, 128));
        assert_eq!(out.a, 255);
        assert!(out.r > 100 && out.r < 160);
        assert!(out.b > 100 && out.b < 160);
    }

    #[test]
    fn fill_and_rounded_rect_alpha() {
        let mut img = Image::new(10, 10);
        img.fill(Color::BLACK);
        assert_eq!(img.pixel(5, 5), Color::BLACK);
        img.draw_rounded_rect(0, 0, 10, 10, 3.0, Color::rgba(255, 0, 0, 255));
        assert_eq!(img.pixel(5, 5), Color::rgba(255, 0, 0, 255));
        // Corner is partially or fully transparent due to rounding.
        assert!(img.pixel(0, 0).r < 255);
        // Clipping works.
        img.fill_rect(-5, -5, 10, 10, Color::rgba(0, 255, 0, 255));
        assert_eq!(img.pixel(4, 4).a, 255);
    }

    #[test]
    fn shadow_blur_preserves_alpha_and_spreads() {
        let mut img = Image::new(9, 9);
        img.fill_rect(4, 4, 1, 1, Color::WHITE);
        let mut shadow = Image::new(9, 9);
        shadow.fill_rect(4, 4, 1, 1, Color::rgba(0, 0, 0, 255));
        // apply blur with white-ish shadow to inspect mask
        shadow_blur(&mut shadow, 2, Color::rgba(0, 0, 0, 80));
        let center = shadow.pixel(4, 4);
        assert!(center.a > 0 && center.a <= 80);
        assert_eq!((center.r, center.g, center.b), (0, 0, 0));
        // Neighbors receive partial alpha: blur spread outside the 1px source.
        let neighbor = shadow.pixel(3, 4);
        assert!(neighbor.a > 0);
        // Radius over 128 is clamped, not rejected.
        let mut big = Image::new(4, 4);
        big.fill(Color::rgba(255, 255, 255, 200));
        shadow_blur(&mut big, 1000, Color::rgba(0, 0, 0, 100));
        // source alpha 200 multiplied by shadow alpha 100 / 255
        assert_eq!(big.pixel(0, 0).a, 78);
    }

    #[test]
    fn draw_shadow_layout_matches_reference() {
        let mut src = Image::new(4, 4);
        src.fill(Color::rgba(255, 255, 255, 255));
        let out = draw_shadow_to_pixmap(&src, 5, Color::rgba(0, 0, 0, 80), 0, 2);
        // pad = 5 + 2 = 7; out = 4 + 2*7 + 0 = 18, height = 4 + 14 + 2 = 20
        assert_eq!(out.width, 18);
        assert_eq!(out.height, 20);
        // Source drawn at (7,7); shifted shadow source at (7,9).
        assert_eq!(out.pixel(7, 7), Color::rgba(255, 255, 255, 255));
        assert_eq!(out.pixel(0, 0).a, 0);
        // Below the source there is shadow (offset +2 and blur).
        assert!(out.pixel(8, 12).a > 0);
    }

    #[test]
    fn opacity_and_composite_and_bgra() {
        let mut img = Image::new(2, 2);
        img.fill(Color::rgba(10, 20, 30, 255));
        let faded = img.with_opacity(0.5);
        assert_eq!(faded.pixel(0, 0).a, 128);
        let mut dst = Image::new(3, 3);
        dst.composite(&img, 1, 1);
        assert_eq!(dst.pixel(1, 1), Color::rgba(10, 20, 30, 255));
        assert_eq!(dst.pixel(0, 0).a, 0);
        assert_eq!(&img.to_bgra()[..4], &[30, 20, 10, 255]);
    }
}
