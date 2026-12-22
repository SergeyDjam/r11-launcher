//! Geometry calculations ported verbatim from the reference
//! `SizesCalculator` (rosa-launcher 2.1.6).

#![forbid(unsafe_code)]

/// Layout constants shared with the QML reference.
pub const TEXT_TO_GRID_SPACING: i32 = 16;
pub const GROUP_TEXT_HEIGHT: i32 = 24;
pub const GRID_WITH_GROUPS_SPACING: i32 = 32;
pub const GRID_COLUMNS: i32 = 7;

/// Calculated dimensions for a given available geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizesCalculator {
    available_width: i32,
    available_height: i32,
}

impl SizesCalculator {
    /// `available_geometry` is the screen/work area in logical pixels.
    /// Mirrors `availableHeight() = availableGeometry().height() + 60`.
    pub fn new(available_geometry_width: i32, available_geometry_height: i32) -> Self {
        Self {
            available_width: available_geometry_width,
            available_height: available_geometry_height + 60,
        }
    }

    pub fn available_width(&self) -> i32 {
        self.available_width
    }

    pub fn available_height(&self) -> i32 {
        self.available_height
    }

    pub fn cell_width(&self) -> i32 {
        let w = self.available_width;
        let h = self.available_height;
        if w >= 1920 {
            140
        } else if w >= 1440 {
            130
        } else if w >= 1280 && h < 1024 {
            120
        } else if w >= 1280 {
            130
        } else if w >= 1024 {
            112
        } else if w >= 800 {
            102
        } else {
            86
        }
    }

    pub fn cell_height(&self) -> i32 {
        let h = self.available_height;
        if h >= 1080 {
            170
        } else if h >= 1024 {
            165
        } else if h >= 900 {
            130
        } else if h >= 850 {
            120
        } else if h >= 800 {
            110
        } else if h >= 750 {
            100
        } else {
            80
        }
    }

    pub fn icon_text_size(&self) -> i32 {
        let w = self.available_width;
        let h = self.available_height;
        if w >= 1920 || (w >= 1280 && h >= 1024) {
            10
        } else if w >= 1024 && h >= 768 {
            9
        } else if w >= 800 && h >= 600 {
            8
        } else {
            7
        }
    }

    pub fn icon_size(&self) -> i32 {
        let h = self.available_height;
        if h >= 1080 {
            96
        } else if h >= 1024 {
            80
        } else if h >= 900 {
            64
        } else if h >= 800 {
            56
        } else if h >= 720 {
            48
        } else {
            32
        }
    }

    /// `(width, height)` of document thumbnails.
    pub fn thumbnails_size(&self) -> (i32, i32) {
        let w = self.available_width;
        let h = self.available_height;
        let tw = if w >= 1920 {
            120
        } else if w >= 1280 {
            106
        } else if w >= 1024 {
            96
        } else if w >= 800 {
            80
        } else {
            32
        };
        let th = if h >= 1080 {
            100
        } else if h >= 1024 {
            88
        } else if h >= 900 {
            64
        } else if h >= 800 {
            56
        } else if h >= 720 {
            48
        } else {
            32
        };
        (tw, th)
    }

    pub fn text_to_grid_spacing(&self) -> i32 {
        TEXT_TO_GRID_SPACING
    }

    pub fn group_text_height(&self) -> i32 {
        GROUP_TEXT_HEIGHT
    }

    pub fn grid_with_groups_spacing(&self) -> i32 {
        GRID_WITH_GROUPS_SPACING
    }

    pub fn grid_columns(&self) -> i32 {
        GRID_COLUMNS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_1920x1080() {
        let s = SizesCalculator::new(1920, 1080);
        assert_eq!(s.available_height(), 1140);
        assert_eq!(s.cell_width(), 140);
        assert_eq!(s.cell_height(), 170);
        assert_eq!(s.icon_text_size(), 10);
        assert_eq!(s.icon_size(), 96);
        assert_eq!(s.thumbnails_size(), (120, 100));
    }

    #[test]
    fn reference_1024x768() {
        let s = SizesCalculator::new(1024, 768);
        assert_eq!(s.available_height(), 828);
        assert_eq!(s.cell_width(), 112);
        assert_eq!(s.cell_height(), 110);
        assert_eq!(s.icon_text_size(), 9);
        assert_eq!(s.icon_size(), 56);
        assert_eq!(s.thumbnails_size(), (96, 56));
    }

    #[test]
    fn reference_1280x1024() {
        let s = SizesCalculator::new(1280, 1024);
        assert_eq!(s.available_height(), 1084);
        assert_eq!(s.cell_width(), 130);
        assert_eq!(s.cell_height(), 170);
        assert_eq!(s.icon_text_size(), 10);
        assert_eq!(s.icon_size(), 96);
        assert_eq!(s.thumbnails_size(), (106, 100));
    }

    #[test]
    fn reference_1280x768_short_screen_branch() {
        let s = SizesCalculator::new(1280, 768);
        assert_eq!(s.available_height(), 828);
        assert_eq!(s.cell_width(), 120);
        assert_eq!(s.cell_height(), 110);
        assert_eq!(s.icon_text_size(), 9);
        assert_eq!(s.icon_size(), 56);
        assert_eq!(s.thumbnails_size(), (106, 56));
    }

    #[test]
    fn constants_match_reference() {
        let s = SizesCalculator::new(800, 600);
        assert_eq!(s.text_to_grid_spacing(), 16);
        assert_eq!(s.group_text_height(), 24);
        assert_eq!(s.grid_with_groups_spacing(), 32);
        assert_eq!(s.grid_columns(), 7);
    }

    #[test]
    fn small_screen_branches() {
        let s = SizesCalculator::new(640, 480);
        assert_eq!(s.cell_width(), 86);
        assert_eq!(s.cell_height(), 80);
        assert_eq!(s.icon_text_size(), 7);
        assert_eq!(s.icon_size(), 32);
        assert_eq!(s.thumbnails_size(), (32, 32));
    }
}
