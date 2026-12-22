//! Image decoding and XDG/KDE-compatible icon and background discovery.
//!
//! Pure Rust: PNG/JPEG decoding is done by the `image` crate (configured with
//! only the pure-Rust `png`/`jpeg` features); no system image libraries.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use r11_config::paths;
use r11_render::Image;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconError {
    Io(String),
    Decode(String),
    Unsupported(String),
}

impl std::fmt::Display for IconError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IconError::Io(e) => write!(f, "cannot read image: {e}"),
            IconError::Decode(e) => write!(f, "cannot decode image: {e}"),
            IconError::Unsupported(e) => write!(f, "unsupported image: {e}"),
        }
    }
}

impl std::error::Error for IconError {}

/// Decode a PNG or JPEG file into an RGBA image.
pub fn load_image(path: &Path) -> Result<Image, IconError> {
    let bytes = fs::read(path).map_err(|e| IconError::Io(e.to_string()))?;
    load_image_bytes(&bytes)
}

/// Decode PNG/JPEG/XPM bytes into an RGBA image.
pub fn load_image_bytes(bytes: &[u8]) -> Result<Image, IconError> {
    if looks_like_xpm(bytes) {
        return parse_xpm(bytes);
    }
    let decoded = image::load_from_memory(bytes).map_err(|e| IconError::Decode(e.to_string()))?;
    let rgba = decoded.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    Image::from_rgba(w, h, rgba.into_raw())
        .ok_or_else(|| IconError::Decode("invalid RGBA buffer".into()))
}

fn looks_like_xpm(bytes: &[u8]) -> bool {
    let prefix = &bytes[..bytes.len().min(64)];
    let text = String::from_utf8_lossy(prefix);
    text.trim_start().starts_with("/* XPM */")
}

/// Minimal pure-Rust XPM (X PixMap) decoder. Legacy KDE4/user icon themes
/// still ship XPM icons; Qt/QIcon in the reference decodes them natively.
pub fn parse_xpm(bytes: &[u8]) -> Result<Image, IconError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| IconError::Decode(format!("XPM is not UTF-8: {e}")))?;
    let strings = extract_c_strings(text);
    let header = strings
        .first()
        .ok_or_else(|| IconError::Decode("XPM: missing header".into()))?;
    let parts: Vec<&str> = header.split_whitespace().collect();
    if parts.len() < 4 {
        return Err(IconError::Decode("XPM: invalid header".into()));
    }
    let parse_dim = |s: &str| {
        s.parse::<u32>()
            .map_err(|_| IconError::Decode(format!("XPM: bad number {s:?}")))
    };
    let width = parse_dim(parts[0])?;
    let height = parse_dim(parts[1])?;
    let ncolors = parse_dim(parts[2])? as usize;
    let cpp = parse_dim(parts[3])? as usize;
    if width == 0 || height == 0 || cpp == 0 || width > 8192 || height > 8192 || ncolors > 65536 {
        return Err(IconError::Decode("XPM: unsupported dimensions".into()));
    }
    let needed = 1usize
        .checked_add(ncolors)
        .and_then(|n| n.checked_add(height as usize))
        .ok_or_else(|| IconError::Decode("XPM: size overflow".into()))?;
    if strings.len() < needed {
        return Err(IconError::Decode("XPM: truncated data".into()));
    }
    let mut colors: HashMap<&[u8], [u8; 4]> = HashMap::with_capacity(ncolors);
    for line in strings.iter().skip(1).take(ncolors) {
        if line.len() < cpp {
            return Err(IconError::Decode("XPM: short color key".into()));
        }
        let (key, rest) = line.split_at(cpp);
        let token = rest
            .split_whitespace()
            .find(|t| !t.starts_with('c') || t.len() > 1)
            .unwrap_or("");
        // Standard form is "<key> c <color> [m <mono>]". Find the token
        // right after the visual ("c") or symbolic ("s") key marker.
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let color_token = tokens
            .windows(2)
            .find(|w| w[0] == "c" || w[0] == "C")
            .map(|w| w[1])
            .or_else(|| {
                tokens
                    .windows(2)
                    .find(|w| w[0] == "s" || w[0] == "S")
                    .map(|w| w[1])
            })
            .or_else(|| tokens.first().copied())
            .unwrap_or(token);
        colors.insert(key.as_bytes(), parse_xpm_color(color_token));
    }
    let row_len = cpp * width as usize;
    let mut pixels = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height as usize {
        let row = &strings[1 + ncolors + y];
        let row_bytes = row.as_bytes();
        if row_bytes.len() < row_len {
            return Err(IconError::Decode("XPM: short pixel row".into()));
        }
        for x in 0..width as usize {
            let key = &row_bytes[x * cpp..(x + 1) * cpp];
            let rgba = colors.get(key).copied().unwrap_or([0, 0, 0, 0]);
            pixels.extend_from_slice(&rgba);
        }
    }
    Image::from_rgba(width, height, pixels)
        .ok_or_else(|| IconError::Decode("XPM: invalid output buffer".into()))
}

fn extract_c_strings(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        i += 1;
        let mut s = String::new();
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'"' {
                i += 1;
                break;
            }
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                match bytes[i] {
                    b'n' => s.push('\n'),
                    b'r' => s.push('\r'),
                    b't' => s.push('\t'),
                    b'\\' => s.push('\\'),
                    b'"' => s.push('"'),
                    other => s.push(other as char),
                }
                i += 1;
                continue;
            }
            // Preserve UTF-8 sequences as chars.
            let ch = text[i..].chars().next().unwrap_or('\u{fffd}');
            s.push(ch);
            i += ch.len_utf8();
        }
        out.push(s);
    }
    out
}

fn parse_xpm_color(token: &str) -> [u8; 4] {
    let t = token.trim();
    if t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("transparent") {
        return [0, 0, 0, 0];
    }
    if let Some(hex) = t.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .bytes()
            .map(|b| (b as char).to_digit(16).unwrap_or(0) as u8)
            .collect();
        let channel = |d: &[u8]| -> u8 {
            let mut v: u32 = 0;
            for &n in d {
                v = v * 16 + n as u32;
            }
            let max = (1u32 << (4 * d.len() as u32)) - 1;
            ((v * 255 + max / 2) / max.max(1)) as u8
        };
        match digits.len() {
            3 => return [digits[0] * 17, digits[1] * 17, digits[2] * 17, 255],
            4 => {
                return [
                    digits[1] * 17,
                    digits[2] * 17,
                    digits[3] * 17,
                    digits[0] * 17,
                ]
            }
            6 => {
                return [
                    digits[0] * 16 + digits[1],
                    digits[2] * 16 + digits[3],
                    digits[4] * 16 + digits[5],
                    255,
                ]
            }
            8 => {
                return [
                    digits[0] * 16 + digits[1],
                    digits[2] * 16 + digits[3],
                    digits[4] * 16 + digits[5],
                    digits[6] * 16 + digits[7],
                ]
            }
            12 => {
                return [
                    channel(&digits[0..4]),
                    channel(&digits[4..8]),
                    channel(&digits[8..12]),
                    255,
                ]
            }
            _ => {}
        }
        // Fallback: parse leading 6 hex digits.
        if digits.len() >= 6 {
            return [
                digits[0] * 16 + digits[1],
                digits[2] * 16 + digits[3],
                digits[4] * 16 + digits[5],
                255,
            ];
        }
    }
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("grey")
        .or_else(|| lower.strip_prefix("gray"))
    {
        if let Ok(p) = rest.parse::<u32>() {
            let v = ((p.min(100) * 255) / 100) as u8;
            return [v, v, v, 255];
        }
    }
    let rgb = match lower.as_str() {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "cyan" | "aqua" => [0, 255, 255],
        "magenta" | "fuchsia" => [255, 0, 255],
        "gray" | "grey" => [128, 128, 128],
        "silver" => [192, 192, 192],
        "maroon" => [128, 0, 0],
        "olive" => [128, 128, 0],
        "lime" => [0, 255, 0],
        "teal" => [0, 128, 128],
        "navy" => [0, 0, 128],
        "purple" => [128, 0, 128],
        "orange" => [255, 165, 0],
        "brown" => [165, 42, 42],
        "pink" => [255, 192, 203],
        _ => [0, 0, 0],
    };
    [rgb[0], rgb[1], rgb[2], 255]
}

/// Decode SVG bytes and render it scaled to fit within `max_w x max_h`.
pub fn render_svg(bytes: &[u8], max_w: u32, max_h: u32) -> Result<Image, IconError> {
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &opts)
        .map_err(|e| IconError::Decode(format!("SVG: {e}")))?;
    let size = tree.size();
    let intrinsic_w = size.width();
    let intrinsic_h = size.height();
    if intrinsic_w <= 0.0 || intrinsic_h <= 0.0 {
        return Err(IconError::Decode("SVG has zero size".into()));
    }
    let max_w = max_w.max(1) as f32;
    let max_h = max_h.max(1) as f32;
    let scale = (max_w / intrinsic_w).min(max_h / intrinsic_h);
    let out_w = (intrinsic_w * scale).round().max(1.0) as u32;
    let out_h = (intrinsic_h * scale).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(out_w, out_h)
        .ok_or_else(|| IconError::Decode("cannot allocate SVG pixmap".into()))?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let data = pixmap.data();
    let mut rgba = Vec::with_capacity(data.len());
    for i in (0..data.len()).step_by(4) {
        // tiny-skia stores premultiplied RGBA; convert to straight alpha.
        let a = data[i + 3];
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let r = ((data[i] as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            let g = ((data[i + 1] as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            let b = ((data[i + 2] as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    Image::from_rgba(out_w, out_h, rgba)
        .ok_or_else(|| IconError::Decode("invalid SVG output buffer".into()))
}

fn to_rgba_image(src: &Image) -> Result<image::RgbaImage, IconError> {
    image::RgbaImage::from_raw(src.width, src.height, src.pixels.clone())
        .ok_or_else(|| IconError::Decode("invalid source image buffer".into()))
}

fn from_rgba_image(img: image::RgbaImage) -> Image {
    let (w, h) = (img.width(), img.height());
    Image::from_rgba(w, h, img.into_raw()).expect("image crate preserves buffer size")
}

/// Scale to an exact size using bilinear filtering (Smooth-equivalent).
pub fn resize_exact(src: &Image, width: u32, height: u32) -> Image {
    if width == 0 || height == 0 || (src.width == width && src.height == height) {
        return src.clone();
    }
    let Ok(rgba) = to_rgba_image(src) else {
        return src.clone();
    };
    let resized = image::imageops::resize(
        &rgba,
        width.max(1),
        height.max(1),
        image::imageops::FilterType::Triangle,
    );
    from_rgba_image(resized)
}

/// Scale preserving aspect ratio so the image fits within `max_w x max_h`.
pub fn resize_fit_within(src: &Image, max_w: u32, max_h: u32) -> Image {
    if src.width == 0 || src.height == 0 || max_w == 0 || max_h == 0 {
        return src.clone();
    }
    let scale = (max_w as f32 / src.width as f32).min(max_h as f32 / src.height as f32);
    let w = ((src.width as f32 * scale).round() as u32).max(1);
    let h = ((src.height as f32 * scale).round() as u32).max(1);
    resize_exact(src, w, h)
}

/// Scale and center-crop to fill `dst_w x dst_h` (background cover mode).
pub fn resize_fit_cover(src: &Image, dst_w: u32, dst_h: u32) -> Image {
    if src.width == 0 || src.height == 0 || dst_w == 0 || dst_h == 0 {
        return Image::new(dst_w, dst_h);
    }
    let scale = (dst_w as f32 / src.width as f32).max(dst_h as f32 / src.height as f32);
    let sw = ((src.width as f32 * scale).round() as u32)
        .max(dst_w)
        .max(1);
    let sh = ((src.height as f32 * scale).round() as u32)
        .max(dst_h)
        .max(1);
    let scaled = resize_exact(src, sw, sh);
    let ox = (sw - dst_w) / 2;
    let oy = (sh - dst_h) / 2;
    let mut out = Image::new(dst_w, dst_h);
    for y in 0..dst_h {
        for x in 0..dst_w {
            out.set_pixel(x, y, scaled.pixel(x + ox, y + oy));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Simple KConfig-like INI reader

type Ini = BTreeMap<String, BTreeMap<String, String>>;

fn parse_ini(text: &str) -> Ini {
    let mut ini: Ini = BTreeMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            ini.entry(section.clone())
                .or_default()
                .insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    ini
}

// ---------------------------------------------------------------------------
// XDG Icon Theme

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeDir {
    pub relative: String,
    pub size: u32,
    pub scalable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeData {
    pub name: String,
    pub root: PathBuf,
    pub dirs: Vec<ThemeDir>,
    pub inherits: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconFormat {
    Png,
    Svg,
    Xpm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconLocation {
    pub path: PathBuf,
    pub format: IconFormat,
}

type FallbackCandidates = HashMap<String, Vec<(usize, PathBuf)>>;
type FallbackScore = (usize, usize, u8, i64);

#[derive(Debug, Clone, Default)]
pub struct IconTheme {
    roots: Vec<PathBuf>,
    theme_name: String,
    themes: Vec<ThemeData>,
    /// Lazily built `basename -> candidate paths` index used as a last-resort
    /// lookup for icons in custom/home theme directories that lack an
    /// `index.theme` or use a different theme name.
    fallback_index: RefCell<Option<FallbackCandidates>>,
}

impl IconTheme {
    /// Load the icon theme configured in KDE config (if readable) or
    /// `hicolor`, searching home and XDG icon directories. Home directories
    /// are listed first so user-installed icons override system ones.
    pub fn load_default() -> Self {
        let home = paths::home_dir();
        let mut roots = vec![
            home.join(".local/share/icons"),
            paths::xdg_data_home().join("icons"),
            home.join(".icons"),
            home.join(".kde/share/icons"),
            home.join(".kde4/share/icons"),
        ];
        for dir in paths::xdg_data_dirs() {
            roots.push(dir.join("icons"));
        }
        roots.push(home.join(".local/share/pixmaps"));
        roots.push(PathBuf::from("/usr/local/share/pixmaps"));
        roots.push(PathBuf::from("/usr/share/pixmaps"));
        let mut deduped = Vec::new();
        for root in roots {
            if !deduped.contains(&root) {
                deduped.push(root);
            }
        }
        let preferred = kde_icon_theme().unwrap_or_else(|| "hicolor".to_string());
        Self::from_roots(deduped, &preferred)
    }

    /// Build a theme cache for explicit roots and preferred theme name.
    pub fn from_roots(roots: Vec<PathBuf>, preferred: &str) -> Self {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = vec![preferred.to_string()];
        while let Some(name) = queue.pop() {
            if name.is_empty() || !seen.insert(name.clone()) {
                continue;
            }
            chain.push(name.clone());
            // Inherits can come from any root; load the first existing index
            // to discover the inheritance chain.
            for root in &roots {
                if let Some(data) = load_theme_data(root, &name) {
                    for parent in data.inherits.iter().rev() {
                        queue.push(parent.clone());
                    }
                    break;
                }
            }
        }
        for fallback in ["hicolor", "Adwaita", "gnome"] {
            if seen.insert(fallback.to_string()) {
                chain.push(fallback.to_string());
            }
        }
        let mut themes = Vec::new();
        for name in chain {
            for root in &roots {
                if let Some(data) = load_theme_data(root, &name) {
                    themes.push(data);
                }
            }
        }
        Self {
            roots,
            theme_name: preferred.to_string(),
            themes,
            fallback_index: RefCell::new(None),
        }
    }

    pub fn theme_name(&self) -> &str {
        &self.theme_name
    }

    /// Locate an icon by name. PNG is preferred, then SVG and XPM.
    pub fn find_icon(&self, name: &str, size: u32) -> Option<IconLocation> {
        if name.is_empty() {
            return None;
        }
        let expanded = expand_icon_path(name);
        let direct = Path::new(&expanded);
        if direct.is_absolute() && direct.is_file() {
            return icon_location(direct);
        }
        // Paths without an extension (`Icon=/home/u/icon`) are also common
        // in hand-written shortcuts: try the usual extensions next to it.
        if direct.is_absolute() || expanded.contains('/') {
            for ext in ["png", "svg", "xpm"] {
                let mut candidate = direct.as_os_str().to_os_string();
                candidate.push(format!(".{ext}"));
                let candidate = PathBuf::from(candidate);
                if candidate.is_file() {
                    return icon_location(&candidate);
                }
            }
            if direct.is_file() {
                return icon_location(direct);
            }
        }
        let clean = expanded
            .strip_suffix(".png")
            .or_else(|| expanded.strip_suffix(".svg"))
            .or_else(|| expanded.strip_suffix(".xpm"))
            .unwrap_or(expanded.as_str());
        for theme in &self.themes {
            let theme_root = theme.root.join(&theme.name);
            let mut dirs = theme.dirs.clone();
            dirs.sort_by_key(|d| {
                let scalable_penalty = if d.scalable { 1 } else { 0 };
                let distance = (d.size as i64 - size as i64).abs();
                (scalable_penalty, distance)
            });
            for dir in dirs {
                let base = theme_root.join(&dir.relative);
                for (ext, format) in [
                    ("png", IconFormat::Png),
                    ("svg", IconFormat::Svg),
                    ("xpm", IconFormat::Xpm),
                ] {
                    let candidate = base.join(format!("{clean}.{ext}"));
                    if candidate.is_file() {
                        return Some(IconLocation {
                            path: candidate,
                            format,
                        });
                    }
                }
            }
        }
        // Unthemed icons: <root>/<name>.png|svg|xpm or root/pixmaps/... .
        for root in &self.roots {
            for base in [root.clone(), root.join("pixmaps"), root.join("hicolor")] {
                for (ext, format) in [
                    ("png", IconFormat::Png),
                    ("svg", IconFormat::Svg),
                    ("xpm", IconFormat::Xpm),
                ] {
                    let candidate = base.join(format!("{clean}.{ext}"));
                    if candidate.is_file() {
                        return Some(IconLocation {
                            path: candidate,
                            format,
                        });
                    }
                }
            }
        }
        // Last resort: index all icon roots (including home-installed themes
        // without index.theme or custom theme names).
        self.find_in_fallback_index(clean, size)
    }

    fn find_in_fallback_index(&self, name: &str, size: u32) -> Option<IconLocation> {
        if self.roots.is_empty() {
            return None;
        }
        if self.fallback_index.borrow().is_none() {
            let mut index: FallbackCandidates = HashMap::new();
            for (root_idx, root) in self.roots.iter().enumerate() {
                index_icon_tree(root, 0, 7, root_idx, &mut index);
            }
            *self.fallback_index.borrow_mut() = Some(index);
        }
        let borrowed = self.fallback_index.borrow();
        let candidates = borrowed.as_ref()?.get(name)?;
        let mut best: Option<(FallbackScore, &PathBuf, IconFormat)> = None;
        for (root_idx, path) in candidates {
            let Some(format) = icon_format_for_path(path) else {
                continue;
            };
            let apps_penalty = if path
                .components()
                .any(|c| c.as_os_str() == "apps" || c.as_os_str() == "pixmaps")
            {
                0
            } else {
                1
            };
            let fmt_rank = match format {
                IconFormat::Png => 0u8,
                IconFormat::Svg => 1,
                IconFormat::Xpm => 2,
            };
            let dir_size = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .and_then(|n| n.split('x').next())
                .and_then(|n| n.parse::<u32>().ok());
            let distance = match dir_size {
                Some(s) => (s as i64 - size as i64).abs(),
                None => 0,
            };
            let score = (*root_idx, apps_penalty, fmt_rank, distance);
            if best.as_ref().map(|(b, _, _)| score < *b).unwrap_or(true) {
                best = Some((score, path, format));
            }
        }
        best.map(|(_, path, format)| IconLocation {
            path: path.clone(),
            format,
        })
    }

    /// Resolve and decode a PNG, JPEG, SVG or XPM icon.
    pub fn load_icon(&self, name: &str, size: u32) -> Option<Image> {
        let loc = self.find_icon(name, size)?;
        match loc.format {
            IconFormat::Png | IconFormat::Xpm => load_image(&loc.path).ok(),
            IconFormat::Svg => {
                let bytes = fs::read(&loc.path).ok()?;
                render_svg(&bytes, size.max(1), size.max(1)).ok()
            }
        }
    }
}

fn expand_icon_path(name: &str) -> String {
    let trimmed = name.trim();
    let value = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    if let Some(rest) = value.strip_prefix("~/") {
        return paths::home_dir().join(rest).to_string_lossy().into_owned();
    }
    if value == "~" {
        return paths::home_dir().to_string_lossy().into_owned();
    }
    if let Some(rest) = value
        .strip_prefix("$HOME/")
        .or_else(|| value.strip_prefix("${HOME}/"))
    {
        return paths::home_dir().join(rest).to_string_lossy().into_owned();
    }
    value.to_string()
}

fn icon_format_for_path(path: &Path) -> Option<IconFormat> {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext)
            if ext.eq_ignore_ascii_case("png")
                || ext.eq_ignore_ascii_case("jpg")
                || ext.eq_ignore_ascii_case("jpeg") =>
        {
            Some(IconFormat::Png)
        }
        Some(ext) if ext.eq_ignore_ascii_case("svg") || ext.eq_ignore_ascii_case("svgz") => {
            Some(IconFormat::Svg)
        }
        Some(ext) if ext.eq_ignore_ascii_case("xpm") => Some(IconFormat::Xpm),
        _ => None,
    }
}

fn icon_location(path: &Path) -> Option<IconLocation> {
    if let Some(format) = icon_format_for_path(path) {
        return Some(IconLocation {
            path: path.to_path_buf(),
            format,
        });
    }
    // Unknown extension: sniff the beginning of the file.
    let mut buf = [0u8; 64];
    let read = fs::File::open(path)
        .ok()
        .and_then(|mut f| std::io::Read::read(&mut f, &mut buf).ok())
        .unwrap_or(0);
    let prefix = String::from_utf8_lossy(&buf[..read]);
    let format = if prefix.trim_start().starts_with("/* XPM */") {
        IconFormat::Xpm
    } else if prefix.to_ascii_lowercase().contains("<svg") {
        IconFormat::Svg
    } else {
        IconFormat::Png
    };
    Some(IconLocation {
        path: path.to_path_buf(),
        format,
    })
}

fn index_icon_tree(
    dir: &Path,
    depth: u32,
    max_depth: u32,
    root_idx: usize,
    index: &mut FallbackCandidates,
) {
    if depth > max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            index_icon_tree(&path, depth + 1, max_depth, root_idx, index);
        } else if icon_format_for_path(&path).is_some() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                index
                    .entry(stem.to_string())
                    .or_default()
                    .push((root_idx, path));
            }
        }
    }
}

fn load_theme_data(root: &Path, name: &str) -> Option<ThemeData> {
    let theme_root = root.join(name);
    let index = theme_root.join("index.theme");
    let text = fs::read_to_string(index).ok()?;
    let ini = parse_ini(&text);
    let header = ini.get("Icon Theme")?;
    let inherits: Vec<String> = header
        .get("Inherits")
        .map(|s| {
            s.split(',')
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let mut dir_names: Vec<String> = header
        .get("Directories")
        .map(|s| {
            s.split(',')
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if let Some(scaled) = header.get("ScaledDirectories") {
        for dir in scaled
            .split(',')
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
        {
            if !dir_names.contains(&dir) {
                dir_names.push(dir);
            }
        }
    }
    let mut dirs = Vec::new();
    for rel in dir_names {
        let Some(sec) = ini.get(&rel) else {
            continue;
        };
        let size = sec
            .get("Size")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(32);
        let scalable = sec
            .get("Type")
            .map(|v| v.eq_ignore_ascii_case("Scalable"))
            .unwrap_or(false)
            || sec
                .get("MinSize")
                .and_then(|v| v.parse::<u32>().ok())
                .is_some();
        dirs.push(ThemeDir {
            relative: rel,
            size,
            scalable,
        });
    }
    if dirs.is_empty() {
        return None;
    }
    Some(ThemeData {
        name: name.to_string(),
        root: root.to_path_buf(),
        dirs,
        inherits,
    })
}

/// Read the UI font family from KDE `kdeglobals` (`[General] Font=`), if set.
pub fn kde_font_family() -> Option<String> {
    let mut candidates = vec![paths::xdg_config_home().join("kdeglobals")];
    let home = paths::home_dir();
    candidates.push(home.join(".kde/share/config/kdeglobals"));
    candidates.push(home.join(".kde4/share/config/kdeglobals"));
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            let ini = parse_ini(&text);
            if let Some(font) = ini.get("General").and_then(|s| s.get("Font")) {
                let family = font.split(',').next().unwrap_or("").trim();
                if !family.is_empty() {
                    return Some(family.to_string());
                }
            }
        }
    }
    None
}

/// Read `[Icons] Theme=` from KDE `kdeglobals` if present.
pub fn kde_icon_theme() -> Option<String> {
    let mut candidates = vec![paths::xdg_config_home().join("kdeglobals")];
    let home = paths::home_dir();
    candidates.push(home.join(".kde/share/config/kdeglobals"));
    candidates.push(home.join(".kde4/share/config/kdeglobals"));
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            let ini = parse_ini(&text);
            if let Some(theme) = ini.get("Icons").and_then(|s| s.get("Theme")) {
                if !theme.is_empty() {
                    return Some(theme.clone());
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Background

/// Find a wallpaper path configured by Plasma (`plasma-desktop-appletsrc`).
pub fn plasma_wallpaper(appletsrc: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(appletsrc).ok()?;
    let ini = parse_ini(&text);
    for (section, keys) in &ini {
        if section.starts_with("Containments][") && section.ends_with("[Wallpaper][image") {
            if let Some(path) = keys.get("wallpaper").filter(|p| !p.is_empty()) {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

/// Resolve the effective background path: Plasma wallpaper (if any), then
/// `$XDG_DATA_DIRS[0]/mdk/backgrounds/rosa-background.jpg`, then
/// `<assets>/background.jpg`.
pub fn background_path(assets_dir: &Path) -> Option<PathBuf> {
    let config_home = paths::xdg_config_home();
    let home = paths::home_dir();
    let appletsrc_candidates = [
        config_home.join("plasma-desktop-appletsrc"),
        home.join(".kde/share/config/plasma-desktop-appletsrc"),
        home.join(".kde4/share/config/plasma-desktop-appletsrc"),
    ];
    for candidate in appletsrc_candidates {
        if let Some(path) = plasma_wallpaper(&candidate) {
            if path.is_file() {
                return Some(path);
            }
        }
    }
    for dir in paths::xdg_data_dirs() {
        let candidate = dir.join("mdk/backgrounds/rosa-background.jpg");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let asset = assets_dir.join("background.jpg");
    if asset.is_file() {
        return Some(asset);
    }
    None
}

pub fn load_background(assets_dir: &Path) -> Option<Image> {
    let path = background_path(assets_dir)?;
    load_image(&path).ok()
}

// ---------------------------------------------------------------------------
// User profile and face

/// `(login, full_name)` from the environment and `/etc/passwd` GECOS field.
pub fn user_identity() -> (String, String) {
    let login = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "user".to_string());
    let mut full = String::new();
    if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
        for line in passwd.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() > 4 && fields[0] == login {
                full = fields[4].split(',').next().unwrap_or("").trim().to_string();
                break;
            }
        }
    }
    (login, full)
}

pub fn user_name() -> String {
    let (login, full) = user_identity();
    if full.is_empty() {
        login
    } else {
        full
    }
}

/// Load the user face: XDG faces/<login>.png, faces/default.png, then
/// assets/default_user_pic.png.
pub fn load_user_face(assets_dir: &Path) -> Option<Image> {
    let (login, _) = user_identity();
    let mut dirs = vec![paths::xdg_data_home()];
    dirs.extend(paths::xdg_data_dirs());
    load_user_face_from(assets_dir, &login, &dirs)
}

/// Hermetic face lookup against explicit XDG data dirs (testable without
/// depending on the ambient user's faces directory).
fn load_user_face_from(assets_dir: &Path, login: &str, dirs: &[PathBuf]) -> Option<Image> {
    for dir in dirs {
        let p = dir.join("faces").join(format!("{login}.png"));
        if p.is_file() {
            if let Ok(img) = load_image(&p) {
                return Some(img);
            }
        }
    }
    for dir in dirs {
        let p = dir.join("faces/default.png");
        if p.is_file() {
            if let Ok(img) = load_image(&p) {
                return Some(img);
            }
        }
    }
    load_image(&assets_dir.join("default_user_pic.png")).ok()
}

/// Built-in product icon used for the tray/window fallback.
pub fn product_icon(assets_dir: &Path) -> Option<Image> {
    for name in ["rosa-icon.png", "r11-launcher.png"] {
        if let Ok(img) = load_image(&assets_dir.join(name)) {
            return Some(img);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(path: &Path, w: u32, h: u32) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
        img.save(path).unwrap();
    }

    #[test]
    fn load_and_resize_png_and_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        write_png(&png, 4, 2);
        let img = load_image(&png).unwrap();
        assert_eq!((img.width, img.height), (4, 2));
        assert_eq!(img.pixel(0, 0), r11_render::Color::rgba(10, 20, 30, 255));
        let scaled = resize_fit_within(&img, 2, 2);
        assert_eq!((scaled.width, scaled.height), (2, 1));
        let cover = resize_fit_cover(&img, 2, 2);
        assert_eq!((cover.width, cover.height), (2, 2));
        assert_eq!(cover.pixel(0, 0).a, 255);
        let exact = resize_exact(&img, 8, 4);
        assert_eq!((exact.width, exact.height), (8, 4));
    }

    #[test]
    fn icon_theme_lookup_prefers_png_and_closest_size() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("icons");
        let hicolor = root.join("hicolor");
        fs::create_dir_all(hicolor.join("32x32/apps")).unwrap();
        fs::create_dir_all(hicolor.join("48x48/apps")).unwrap();
        fs::write(
            hicolor.join("index.theme"),
            "[Icon Theme]\nName=Hicolor\nDirectories=32x32/apps,48x48/apps\n\n[32x32/apps]\nSize=32\nType=Threshold\n\n[48x48/apps]\nSize=48\nType=Threshold\n",
        )
        .unwrap();
        write_png(&hicolor.join("32x32/apps/firefox.png"), 2, 2);
        write_png(&hicolor.join("48x48/apps/firefox.png"), 2, 2);
        let theme = IconTheme::from_roots(vec![root], "hicolor");
        let loc = theme.find_icon("firefox", 46).unwrap();
        assert!(loc.path.ends_with("48x48/apps/firefox.png"));
        assert_eq!(loc.format, IconFormat::Png);
        let loc = theme.find_icon("firefox", 20).unwrap();
        assert!(loc.path.ends_with("32x32/apps/firefox.png"));
        assert!(theme.load_icon("firefox", 46).is_some());
        assert!(theme.find_icon("missing", 46).is_none());
    }

    #[test]
    fn icon_theme_inherits_and_handles_svg() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("icons");
        let custom = root.join("Custom");
        let parent = root.join("Parent");
        fs::create_dir_all(custom.join("48x48/apps")).unwrap();
        fs::create_dir_all(parent.join("48x48/apps")).unwrap();
        fs::write(custom.join("index.theme"), "[Icon Theme]\nName=Custom\nInherits=Parent\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\n").unwrap();
        fs::write(
            parent.join("index.theme"),
            "[Icon Theme]\nName=Parent\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\n",
        )
        .unwrap();
        write_png(&custom.join("48x48/apps/a.png"), 1, 1);
        fs::write(parent.join("48x48/apps/b.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"><rect width=\"8\" height=\"8\" fill=\"#ff0000\"/></svg>").unwrap();
        let theme = IconTheme::from_roots(vec![root], "Custom");
        assert!(theme.find_icon("a", 48).is_some());
        let b = theme.find_icon("b", 48).unwrap();
        assert_eq!(b.format, IconFormat::Svg);
        let img = theme.load_icon("b", 16).expect("SVG icon rendered");
        assert_eq!((img.width, img.height), (16, 16));
        let px = img.pixel(8, 8);
        assert!(px.r > 240 && px.g < 20 && px.b < 20 && px.a > 240);
    }

    #[test]
    fn svg_render_respects_aspect_and_alpha() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#00ff00" fill-opacity="0.5"/></svg>"##;
        let img = render_svg(svg, 40, 40).unwrap();
        assert_eq!((img.width, img.height), (40, 20));
        let c = img.pixel(10, 10);
        assert!(c.g > 240 && c.a > 100 && c.a < 160);
        assert!(render_svg(b"not svg", 10, 10).is_err());
    }

    #[test]
    fn plasma_wallpaper_and_fallback_background() {
        let dir = tempfile::tempdir().unwrap();
        let appletsrc = dir.path().join("plasma-desktop-appletsrc");
        let wp = dir.path().join("wall.png");
        write_png(&wp, 2, 2);
        fs::write(
            &appletsrc,
            format!(
                "[Containments][1][Wallpaper][image]\nwallpaper={}\n",
                wp.display()
            ),
        )
        .unwrap();
        assert_eq!(plasma_wallpaper(&appletsrc), Some(wp));
        // Missing appletsrc yields None.
        assert_eq!(plasma_wallpaper(&dir.path().join("nope")), None);
    }

    #[test]
    fn xpm_icons_decode_and_unindexed_home_theme_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("icons");
        let apps = root.join("Custom/48x48/apps");
        fs::create_dir_all(&apps).unwrap();
        // Theme directory intentionally has no index.theme (common for
        // icons dropped into ~/.local/share/icons or user themes).
        let xpm = "/* XPM */\nstatic char *legacy[] = {\n\"2 2 3 1\",\n\"a c #ff0000\",\n\"b c None\",\n\"c c #00ff00\",\n\"ab\",\n\"ca\"\n};\n";
        let path = apps.join("legacy.xpm");
        fs::write(&path, xpm).unwrap();
        write_png(&apps.join("homepng.png"), 2, 2);
        let theme = IconTheme::from_roots(vec![root], "SomeMissingTheme");
        let loc = theme.find_icon("legacy", 48).unwrap();
        assert_eq!(loc.format, IconFormat::Xpm);
        let img = theme.load_icon("legacy", 48).unwrap();
        assert_eq!((img.width, img.height), (2, 2));
        let red = img.pixel(0, 0);
        assert!(red.r > 240 && red.g < 10 && red.a == 255);
        assert_eq!(img.pixel(1, 0).a, 0);
        let green = img.pixel(0, 1);
        assert!(green.g > 240 && green.r < 10 && green.a == 255);
        // Fallback index resolves the PNG as well.
        assert!(theme.find_icon("homepng", 48).is_some());
        // Absolute path with unknown extension is sniffed as XPM.
        let weird = apps.join("legacy-icon");
        fs::copy(&path, &weird).unwrap();
        let direct = IconTheme::default()
            .find_icon(&weird.to_string_lossy(), 48)
            .unwrap();
        assert_eq!(direct.format, IconFormat::Xpm);
    }

    #[test]
    fn bundled_reference_assets_decode() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut checked = 0;
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("png") {
                continue;
            }
            let img = load_image(&path)
                .unwrap_or_else(|e| panic!("cannot decode {}: {e}", path.display()));
            assert!(img.width > 0 && img.height > 0);
            assert!(
                (0..img.pixels.len())
                    .step_by(4)
                    .any(|i| img.pixels[i + 3] != 0),
                "{} is fully transparent",
                path.display()
            );
            checked += 1;
        }
        assert!(
            checked >= 20,
            "expected reference PNG assets, got {checked}"
        );
        // Spot-check the reference UI textures used by TopBar/BottomBar.
        let search = load_image(&dir.join("search_bar_bg.png")).unwrap();
        let px = search.pixel(search.width / 2, search.height / 2);
        assert!(
            px.a > 0 || (0..search.pixels.len()).any(|i| i % 4 == 3 && search.pixels[i] > 0),
            "search_bar_bg fully transparent: {px:?}"
        );
        let session = load_image(&dir.join("session_buttons_bg.png")).unwrap();
        let px = session.pixel(session.width / 2, session.height / 2);
        assert!(px.a > 0, "session_buttons_bg center transparent: {px:?}");
    }

    #[test]
    fn user_identity_and_face_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("assets");
        write_png(&assets.join("default_user_pic.png"), 2, 2);
        // Hermetic lookup: ambient faces directories must not affect the test.
        let face = load_user_face_from(&assets, "tester", &[]).unwrap();
        assert_eq!((face.width, face.height), (2, 2));
        // A matching user face wins over faces/default.png and the asset.
        let data = dir.path().join("data");
        write_png(&data.join("faces/tester.png"), 3, 3);
        write_png(&data.join("faces/default.png"), 4, 4);
        let dirs = [data.clone()];
        let face = load_user_face_from(&assets, "tester", &dirs).unwrap();
        assert_eq!((face.width, face.height), (3, 3));
        // Without a login-specific face, faces/default.png is used.
        let face = load_user_face_from(&assets, "other", &dirs).unwrap();
        assert_eq!((face.width, face.height), (4, 4));
        let (login, _) = user_identity();
        assert!(!login.is_empty());
        assert!(!user_name().is_empty());
        // The public loader never fails when faces are unavailable.
        assert!(load_user_face(&assets).is_some());
    }
}
