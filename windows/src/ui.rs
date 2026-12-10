//! Pixel math for the Windows UI: scaling layouts by the monitor's DPI and
//! anti-aliased rounded corners for the tray icon. Pure, tested on every OS.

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
}
