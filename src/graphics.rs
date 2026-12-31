//! Hand-drawn vector icons, the fallback LED display and procedural demo artwork.

use rune::{Color, LineCap, Path, Pixels, Shape};

use crate::theme::{Pal, VIS_COLS, VIS_ROWS};

// ─────────────────────────────────────────────────────────────────────────────
// Icons (16×16 local view box; stretched to the element's size)
// ─────────────────────────────────────────────────────────────────────────────

pub fn logo_bolt(color: Color, size: f32) -> rune::El {
    let shape = Shape::new().view_box(16.0, 16.0).fill(
        vec![
            [9.6, 1.0],
            [3.0, 9.0],
            [7.3, 9.0],
            [6.0, 15.0],
            [13.0, 6.8],
            [8.7, 6.8],
        ],
        color,
    );
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn play_icon(color: Color, size: f32) -> rune::El {
    let shape = Shape::new().view_box(16.0, 16.0).fill(
        vec![[4.6, 2.2], [13.8, 8.0], [4.6, 13.8]],
        color,
    );
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn pause_icon(color: Color, size: f32) -> rune::El {
    let shape = Shape::new()
        .view_box(16.0, 16.0)
        .rect([3.6, 2.4, 3.4, 11.2], color)
        .rect([9.0, 2.4, 3.4, 11.2], color);
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn prev_icon(color: Color, size: f32) -> rune::El {
    let shape = Shape::new()
        .view_box(16.0, 16.0)
        .rect([3.0, 2.8, 2.2, 10.4], color)
        .fill(vec![[12.8, 2.6], [5.6, 8.0], [12.8, 13.4]], color);
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn next_icon(color: Color, size: f32) -> rune::El {
    let shape = Shape::new()
        .view_box(16.0, 16.0)
        .rect([10.8, 2.8, 2.2, 10.4], color)
        .fill(vec![[3.2, 2.6], [10.4, 8.0], [3.2, 13.4]], color);
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn stop_icon(color: Color, size: f32) -> rune::El {
    let shape = Shape::new().view_box(16.0, 16.0).rect([3.6, 3.6, 8.8, 8.8], color);
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn search_icon(color: Color, size: f32) -> rune::El {
    let shape = Shape::new().view_box(16.0, 16.0).stroke_svg(
        "M7 2.4 A4.6 4.6 0 1 0 7 11.6 A4.6 4.6 0 1 0 7 2.4 Z M10.5 10.5 L14 14",
        1.7,
        LineCap::Round,
        color,
    );
    rune::canvas(shape).size(size, size).a11y_hidden()
}

pub fn speaker_icon(muted: bool, color: Color, size: f32) -> rune::El {
    let mut shape = Shape::new()
        .view_box(16.0, 16.0)
        .fill_svg("M2.2 5.8 H5.4 L9.6 2.6 V13.4 L5.4 10.2 H2.2 Z", color);
    if muted {
        shape = shape.stroke_svg(
            "M11.4 5.8 L14.4 10.2 M14.4 5.8 L11.4 10.2",
            1.6,
            LineCap::Round,
            color,
        );
    } else {
        shape = shape.stroke_svg(
            "M11.4 5.4 Q13.6 8 11.4 10.6 M13.0 3.4 Q16.3 8 13.0 12.6",
            1.4,
            LineCap::Round,
            color,
        );
    }
    rune::canvas(shape).size(size, size).a11y_hidden()
}

/// A fifth-note glyph for the empty cover placeholder.
pub fn note_icon(color: Color, size: f32) -> rune::El {
    let head = Path::new()
        .move_to([4.0, 13.0])
        .cubic_to([4.0, 10.2], [8.6, 9.6], [9.4, 11.4])
        .cubic_to([10.0, 12.9], [7.0, 14.8], [4.6, 14.1])
        .cubic_to([4.1, 13.8], [3.9, 13.4], [4.0, 13.0])
        .close();
    let shape = Shape::new()
        .view_box(20.0, 20.0)
        .fill_path(&head, color)
        .rect([8.9, 3.4, 1.6, 8.2], color)
        .fill(
            vec![[8.9, 2.4], [15.8, 4.4], [15.8, 7.0], [8.9, 5.0]],
            color,
        );
    rune::canvas(shape).size(size, size).a11y_hidden()
}

// ─────────────────────────────────────────────────────────────────────────────
// LED spectrum for GPU warm-up and fallback
// ─────────────────────────────────────────────────────────────────────────────

/// Classic Winamp spectrum analyser: 32 × 10 LED blocks coloured bottom-to-top with the
/// original VISCOLOR ramp (green → yellow → orange → red) over a dotted blue-black matrix.
pub fn visualizer_shape(levels: &[f32; VIS_COLS], p: &Pal) -> Shape {
    let w = 318.0;
    let h = 46.0;
    let col_gap = 2.9;
    let bw = (w - col_gap * (VIS_COLS as f32 - 1.0)) / VIS_COLS as f32;
    let cell_h = 3.1;
    let cell_gap = 1.25;
    let bottom = h - 1.0;

    // Black matrix with a blue dotted grid, like the classic analyser background.
    let mut s = Shape::new().view_box(w, h).rect([0.0, 0.0, w, h], Color::srgb(0x020307));
    for gx in 0..40 {
        for gy in 0..9 {
            let x = gx as f32 * 8.0 + 1.5;
            let y = gy as f32 * 5.0 + 2.0;
            s = s.rect([x, y, 1.0, 1.0], p.vis_grid.alpha(0.55));
        }
    }
    s = s.rect([0.0, h - 0.9, w, 0.9], p.vis_grid.alpha(0.8));

    for (i, &level) in levels.iter().enumerate() {
        let lit = (level * VIS_ROWS as f32).round() as usize;
        let x = i as f32 * (bw + col_gap);
        for r in 0..VIS_ROWS {
            let y = bottom - (r as f32 + 1.0) * cell_h - r as f32 * cell_gap;
            let color = if r < lit { p.vis_colors[r] } else { p.vis_unlit };
            s = s.rect([x, y, bw, cell_h], color);
        }
    }
    s
}

// ─────────────────────────────────────────────────────────────────────────────
// Procedural covers for the offline demo fixture
// ─────────────────────────────────────────────────────────────────────────────

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xff) as f32,
        ((hex >> 8) & 0xff) as f32,
        (hex & 0xff) as f32,
    ]
}

struct CoverPalette {
    top: [f32; 3],
    bottom: [f32; 3],
    a: [f32; 3],
    b: [f32; 3],
    ink: [f32; 3],
    cream: [f32; 3],
}

fn cover_palette(seed: usize) -> CoverPalette {
    let sets: [(u32, u32, u32, u32, u32, u32); 6] = [
        (0x120a2e, 0x3a0f3f, 0xff5d5d, 0xffb347, 0x160b24, 0xffe9c2),
        (0x051b2e, 0x0b3a52, 0x38bdf8, 0xf0abfc, 0x041420, 0xe0f2fe),
        (0x1b0d05, 0x3d1a08, 0xff8a3d, 0xffd166, 0x1a0c04, 0xfff3d6),
        (0x061a1a, 0x0c3b34, 0x2dd4bf, 0xd9f99d, 0x041311, 0xecfeff),
        (0x1c0a0a, 0x451111, 0xff6b6b, 0xffc857, 0x160707, 0xfff1e6),
        (0x16102b, 0x2c2160, 0x8b5cf6, 0x22d3ee, 0x0d0920, 0xeef2ff),
    ];
    let (top, bottom, a, b, ink, cream) = sets[seed % sets.len()];
    CoverPalette {
        top: rgb(top),
        bottom: rgb(bottom),
        a: rgb(a),
        b: rgb(b),
        ink: rgb(ink),
        cream: rgb(cream),
    }
}

/// A 200×200 abstract sleeve: sunsets, rings, bands or blocks over print grain.
pub fn demo_cover(seed: usize) -> Pixels {
    const SIDE: u32 = 200;
    let p = cover_palette(seed);
    let motif = (seed / 2) % 4;
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);

    for y in 0..SIDE {
        for x in 0..SIDE {
            let u = x as f32 / (SIDE - 1) as f32;
            let v = y as f32 / (SIDE - 1) as f32;
            let mut c = mix(p.top, p.bottom, v * 0.95 + 0.05 * (u * 3.0).sin());

            match motif {
                0 => {
                    // Retro sun sinking into a lined horizon.
                    let (cx, cy, r) = (0.5, 0.43, 0.30);
                    let dx = (u - cx) / r;
                    let dy = (v - cy) / r;
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < 1.0 {
                        c = mix(p.a, p.b, (v - 0.14).clamp(0.0, 0.7) / 0.7);
                        let stripe = if v > 0.45 {
                            ((v - 0.45) * 22.0) % 1.0
                        } else {
                            0.0
                        };
                        if v > 0.45 && stripe < 0.28 + (v - 0.45) * 0.8 {
                            c = mix(p.top, p.ink, 0.45);
                        }
                    }
                    let horizon = 0.68;
                    if v > horizon {
                        c = mix(p.ink, p.top, (v - horizon) * 0.9);
                        // Neon ground grid.
                        let gx = (u * 11.0).fract();
                        let gy = ((v - horizon) / (1.0 - horizon) * 5.0).fract();
                        if gx < 0.06 || gy < 0.08 {
                            c = mix(c, p.a, 0.55);
                        }
                    } else if (v - horizon).abs() < 0.012 {
                        c = p.b;
                    }
                }
                1 => {
                    // Concentric vinyl rings with an off-centre hot core.
                    let (cx, cy) = (0.54, 0.46);
                    let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt();
                    let ring = (d * 22.0).fract();
                    if ring < 0.20 {
                        c = mix(c, p.a, 0.85 * (1.0 - d * 0.5));
                    } else if ring > 0.80 {
                        c = mix(c, p.b, 0.55 * (1.0 - d * 0.4));
                    }
                    if d < 0.17 {
                        c = mix(p.b, p.cream, 0.35 + 0.4 * ((u - cx) + (v - cy) + 0.3));
                    }
                    if d > 0.30 && d < 0.328 {
                        c = p.cream;
                    }
                    // Corner label block.
                    if u > 0.76 && v > 0.80 && u < 0.94 && v < 0.93 {
                        c = p.a;
                    }
                }
                2 => {
                    // Diagonal colour bands with a paper-cut circle.
                    let q = u * 0.82 + v * 0.62;
                    let band = ((q * 4.2 + (seed as f32) * 0.13).sin() * 0.5 + 0.5).powf(1.5);
                    c = mix(p.top, p.a, band * 0.82);
                    let band2 = ((u * 0.55 - v * 0.9 + 0.3).sin() * 0.5 + 0.5).powf(4.0);
                    c = mix(c, p.b, band2 * 0.65);
                    let d = ((u - 0.34).powi(2) + (v - 0.62).powi(2)).sqrt();
                    if d < 0.25 {
                        c = mix(p.ink, p.a, 0.18 + (u - 0.12) * 0.5);
                    } else if d < 0.27 {
                        c = p.cream;
                    }
                    if (u - 0.77).abs() < 0.035 && v < 0.72 {
                        c = p.cream;
                    }
                    if (v - 0.24).abs() < 0.035 && u > 0.66 {
                        c = p.cream;
                    }
                }
                _ => {
                    // Colour-block collage: offset quarters, dot grid and a diagonal slash.
                    let left = u < 0.58;
                    let top = v < 0.55;
                    match (left, top) {
                        (true, true) => c = mix(p.a, p.b, u * 0.9),
                        (false, true) => c = mix(p.top, p.ink, 0.4 + 0.5 * v),
                        (true, false) => c = mix(p.ink, p.top, 0.2 + 0.6 * u),
                        (false, false) => c = mix(p.b, p.a, (v - 0.55) * 1.8),
                    }
                    // Dotted halftone in the lower-left block.
                    if left && !top {
                        let cx = (u * 9.0).fract() - 0.5;
                        let cy = ((v - 0.55) / 0.45 * 5.0).fract() - 0.5;
                        let r = 0.10 + (v - 0.55) * 0.55;
                        if (cx * cx + cy * cy).sqrt() < r {
                            c = mix(c, p.cream, 0.80);
                        }
                    }
                    // A tilted bright slash.
                    let slash = (u - 0.58) * 0.85 + (v - 0.55) * 0.55;
                    if slash.abs() < 0.045 {
                        c = p.cream;
                    }
                    // Outline square.
                    if u > 0.64 && u < 0.90 && v > 0.12 && v < 0.42 {
                        let edge = (u - 0.64).min(0.90 - u).min(v - 0.12).min(0.42 - v);
                        if edge < 0.025 {
                            c = p.ink;
                        }
                    }
                }
            }

            // Vignette + fine print grain.
            let dx = u - 0.5;
            let dy = v - 0.5;
            let vig = 1.0 - 0.32 * (dx * dx + dy * dy) * 2.0;
            let mut g = (x
                .wrapping_mul(374_761_393)
                .wrapping_add(y.wrapping_mul(668_265_263))
                .wrapping_add((seed as u32).wrapping_mul(1_274_126_177))
                % 255) as f32
                / 255.0
                - 0.5;
            g *= 8.0;
            rgba.extend_from_slice(&[
                (c[0] * vig + g).clamp(0.0, 255.0) as u8,
                (c[1] * vig + g).clamp(0.0, 255.0) as u8,
                (c[2] * vig + g).clamp(0.0, 255.0) as u8,
                255,
            ]);
        }
    }
    Pixels::from_rgba(SIDE, SIDE, rgba)
}
