//! Pixel math and colours for the Windows UI: scaling layouts by the monitor's
//! DPI, anti-aliased rounded corners for the tray icon, light and dark
//! palettes. Pure, tested on every OS.

/// The DPI that layouts are designed for (100 % scaling).
pub const BASE_DPI: u32 = 96;

/// Scales a length designed at 96 DPI to `dpi`, rounding to the nearest pixel.
pub fn scale(v: i32, dpi: u32) -> i32 {
    let dpi = if dpi == 0 { BASE_DPI } else { dpi } as i64;
    let scaled = i64::from(v) * dpi;
    let half = BASE_DPI as i64 / 2;
    (if scaled >= 0 {
        (scaled + half) / BASE_DPI as i64
    } else {
        (scaled - half) / BASE_DPI as i64
    }) as i32
}

/// `(x, y, width, height)` scaled to `dpi`.
pub fn scale_rect(r: (i32, i32, i32, i32), dpi: u32) -> (i32, i32, i32, i32) {
    (
        scale(r.0, dpi),
        scale(r.1, dpi),
        scale(r.2, dpi),
        scale(r.3, dpi),
    )
}

/// How much of pixel `(x, y)` lies inside a `size`×`size` square with corners
/// rounded by `radius`: 0.0 (outside) to 1.0 (inside). Sampled 4×4 per pixel,
/// so the corners come out smooth.
pub fn coverage(x: u32, y: u32, size: u32, radius: f32) -> f32 {
    const N: u32 = 4;
    let size = size as f32;
    let inside = |px: f32, py: f32| {
        let cx = px.clamp(radius, size - radius);
        let cy = py.clamp(radius, size - radius);
        (px - cx).powi(2) + (py - cy).powi(2) <= radius * radius
    };
    let mut hits = 0;
    for i in 0..N {
        for j in 0..N {
            let px = x as f32 + (i as f32 + 0.5) / N as f32;
            let py = y as f32 + (j as f32 + 0.5) / N as f32;
            if inside(px, py) {
                hits += 1;
            }
        }
    }
    hits as f32 / (N * N) as f32
}

/// Font height (negative: character height) for `points` at `dpi`.
pub fn font_height(points: i32, dpi: u32) -> i32 {
    -scale(points * 4, dpi) / 3
}

/// A GDI `COLORREF` (0x00BBGGRR) from red, green and blue.
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (b as u32) << 16 | (g as u32) << 8 | r as u32
}

/// Colours of the settings window, close to Windows 11's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    /// Window background.
    pub background: u32,
    pub text: u32,
    /// Secondary text: unselected tabs, disabled controls.
    pub muted: u32,
    /// Background of text boxes and lists.
    pub field: u32,
    /// The selected tab's underline.
    pub accent: u32,
    /// The line under the tabs.
    pub separator: u32,
}

impl Palette {
    pub const LIGHT: Palette = Palette {
        dark: false,
        background: rgb(0xFF, 0xFF, 0xFF),
        text: rgb(0x1A, 0x1A, 0x1A),
        muted: rgb(0x5F, 0x5F, 0x5F),
        field: rgb(0xFF, 0xFF, 0xFF),
        accent: rgb(0x00, 0x5F, 0xB8),
        separator: rgb(0xE5, 0xE5, 0xE5),
    };
    pub const DARK: Palette = Palette {
        dark: true,
        background: rgb(0x20, 0x20, 0x20),
        text: rgb(0xFF, 0xFF, 0xFF),
        muted: rgb(0xA0, 0xA0, 0xA0),
        field: rgb(0x2B, 0x2B, 0x2B),
        accent: rgb(0x60, 0xCD, 0xFF),
        separator: rgb(0x3A, 0x3A, 0x3A),
    };

    pub fn new(dark: bool) -> Self {
        if dark {
            Self::DARK
        } else {
            Self::LIGHT
        }
    }
}

/// Whether apps should be dark, from the registry value
/// `HKCU\…\Themes\Personalize\AppsUseLightTheme` (absent: light).
pub fn apps_dark(apps_use_light_theme: Option<u32>) -> bool {
    apps_use_light_theme == Some(0)
}

/// Dark context menus need `SetPreferredAppMode` (uxtheme ordinal 135),
/// which has that meaning from Windows 10 1903 (build 18362).
pub fn dark_menus_supported(build: u32) -> bool {
    build >= 18362
}

/// Relative luminance (0–255) of a `COLORREF`, to check contrast.
pub fn luminance(c: u32) -> u32 {
    let (r, g, b) = (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF);
    (r * 299 + g * 587 + b * 114) / 1000
}

/// A 32-bit `.bmp` file from top-down BGRA pixels (for CI screenshots).
pub fn bmp(width: u32, height: u32, bgra: &[u8]) -> Vec<u8> {
    let data = width as usize * height as usize * 4;
    assert_eq!(bgra.len(), data, "pixel buffer size");
    let mut out = Vec::with_capacity(54 + data);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + data) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(-(height as i32)).to_le_bytes()); // top-down
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]); // BI_RGB, sizes and palette unused
    out.extend_from_slice(bgra);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling() {
        assert_eq!(scale(20, 96), 20);
        assert_eq!(scale(20, 120), 25);
        assert_eq!(scale(20, 144), 30);
        assert_eq!(scale(25, 144), 38, "37.5 rounds up");
        assert_eq!(scale(-12, 144), -18);
        assert_eq!(scale(10, 0), 10, "unknown DPI = 100 %");
        assert_eq!(scale_rect((10, 20, 30, 40), 192), (20, 40, 60, 80));
    }

    #[test]
    fn font_heights() {
        assert_eq!(font_height(9, 96), -12);
        assert_eq!(font_height(9, 144), -18);
    }

    #[test]
    fn rounded_corners() {
        // Middle and edges are inside; the very corner is outside.
        assert_eq!(coverage(16, 16, 32, 6.0), 1.0);
        assert_eq!(coverage(0, 16, 32, 6.0), 1.0);
        assert_eq!(coverage(0, 0, 32, 6.0), 0.0);
        assert_eq!(coverage(31, 31, 32, 6.0), 0.0);
        // On the curve: partly covered, so the edge is smooth.
        let c = coverage(1, 2, 32, 6.0);
        assert!(c > 0.0 && c < 1.0, "{c}");
        // Symmetric.
        assert_eq!(coverage(1, 2, 32, 6.0), coverage(30, 29, 32, 6.0));
    }

    #[test]
    fn bmp_header() {
        let b = bmp(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]);
        assert_eq!(&b[..2], b"BM");
        assert_eq!(b.len(), 54 + 8);
        assert_eq!(u32::from_le_bytes(b[2..6].try_into().unwrap()), 62);
        assert_eq!(i32::from_le_bytes(b[22..26].try_into().unwrap()), -1);
        assert_eq!(u16::from_le_bytes(b[28..30].try_into().unwrap()), 32);
        assert_eq!(&b[54..], &[1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn palettes_have_contrast() {
        assert_eq!(rgb(0x12, 0x34, 0x56), 0x0056_3412);
        for p in [Palette::LIGHT, Palette::DARK] {
            let (bg, text) = (luminance(p.background), luminance(p.text));
            assert!(bg.abs_diff(text) > 180, "{p:?}");
            assert!(luminance(p.muted).abs_diff(bg) > 70, "{p:?}");
            assert!(luminance(p.accent).abs_diff(bg) > 70, "{p:?}");
        }
        assert!(luminance(Palette::DARK.background) < 64);
        assert!(luminance(Palette::LIGHT.background) > 192);
        assert_eq!(Palette::new(true), Palette::DARK);
        assert!(!Palette::new(false).dark);
    }

    #[test]
    fn system_theme() {
        assert!(apps_dark(Some(0)));
        assert!(!apps_dark(Some(1)));
        assert!(!apps_dark(None), "no value: Windows' default, light");
        assert!(!dark_menus_supported(17763), "1809");
        assert!(dark_menus_supported(18362), "1903");
        assert!(dark_menus_supported(26100), "Windows 11 24H2");
    }
}
