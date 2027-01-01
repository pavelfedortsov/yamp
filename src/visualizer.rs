//! The LCD and expanded display share one Metal pipeline. The playback clock
//! drives the effects so they follow pauses and seeks.

use std::sync::LazyLock;

use rune::{Color, El, ElementShader, Pixels, ShaderSpec, ShaderStatus, canvas, el, text};

use crate::analyzer::{Frame, HISTORY, LANES, TRACE, WAVE_POINTS};
use crate::graphics::visualizer_shape;
use crate::model::PlayStatus;
use crate::state::State;
use crate::theme::{Pal, VIS_COLS, ui};

pub static SHADER: LazyLock<ShaderSpec> =
    LazyLock::new(|| ShaderSpec::new(include_str!("visualizer.wgsl")));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Effect {
    #[default]
    Classic,
    Aurora,
    Prism,
    Orbit,
    Scope,
    Ridges,
    Cubic,
    Dots,
    Tracker,
    Phase,
    Noel,
}

impl Effect {
    pub const ALL: [Self; 11] = [
        Self::Classic,
        Self::Aurora,
        Self::Prism,
        Self::Orbit,
        Self::Scope,
        Self::Ridges,
        Self::Cubic,
        Self::Dots,
        Self::Tracker,
        Self::Phase,
        Self::Noel,
    ];

    pub fn needs_traces(self) -> bool {
        matches!(self, Self::Tracker | Self::Phase)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Aurora => "aurora",
            Self::Prism => "prism",
            Self::Orbit => "orbit",
            Self::Scope => "scope",
            Self::Ridges => "ridges",
            Self::Cubic => "cubic",
            Self::Dots => "dots",
            Self::Tracker => "tracker",
            Self::Phase => "phase",
            Self::Noel => "noel",
        }
    }

    pub fn step(self, reverse: bool) -> Self {
        let count = Self::ALL.len();
        let offset = if reverse { count - 1 } else { 1 };
        Self::ALL[(self as usize + offset) % count]
    }
}

/// Deterministic input for the offline UI scenes, which have no audio file.
fn demo(time: f64, effect: Effect) -> Frame {
    let t = time as f32;
    let bands = std::array::from_fn(|row| {
        let t = t - row as f32 * 0.06;
        std::array::from_fn(|i| {
            let x = i as f32 / (VIS_COLS - 1) as f32;
            (0.48
                + 0.19 * (x * 17.0 + t * 3.1).sin()
                + 0.15 * (x * 31.0 - t * 5.4).sin()
                + 0.17 * (x * 7.0 + t * 1.7).sin()
                + 0.12 * (x * 81.0 + t * 3.7).cos())
            .clamp(0.06, 1.0)
        })
    });
    let peaks = std::array::from_fn(|i| {
        bands.iter().enumerate().fold(0.0_f32, |p, (row, b)| p.max(b[i] - row as f32 * 0.03))
    });
    let wave = std::array::from_fn(|i| {
        let x = i as f32 / WAVE_POINTS as f32;
        0.44 * (x * 26.0 + t).sin()
            + 0.24 * (x * 52.0 - t).cos()
            + 0.16 * (x * 120.0 + t * 4.0).sin()
            + 0.1 * (x * 255.0 - t).sin()
    });
    let dots = std::array::from_fn(|row| {
        std::array::from_fn(|lane| {
            let k = lane as f32;
            let age = t - row as f32 * 0.05;
            let key = 40.0 + 31.0 * (age * (0.9 + k * 0.14) + k * 5.2).sin();
            [(key.round() + 0.5) / 84.0, 0.6 + 0.32 * (age * 3.0 + k).sin()]
        })
    });
    let traces = effect.needs_traces().then(|| {
        std::sync::Arc::new(std::array::from_fn(|lane| {
            std::array::from_fn(|i| {
                let k = lane as f32;
                let a = std::f32::consts::TAU * i as f32 / (TRACE / 2) as f32;
                let r =
                    0.53 + 0.24 * (a * (2.0 + k % 4.0) + k + t * 1.3).sin() + 0.16 * (a + k + t).cos();
                rustfft::num_complex::Complex32::from_polar(r, a + 0.36 * (a * 3.0 + t + k).sin())
            })
        }))
    });
    Frame { time, bands, peaks, wave, dots, traces }
}

pub fn frame(s: &State) -> Frame {
    match s.play_state {
        PlayStatus::Loading => {
            let mut f = Frame::default();
            let sweep = (0.5 + 0.5 * (s.anim_time * 2.8).sin()) * VIS_COLS as f32;
            f.bands[0] = std::array::from_fn(|i| (0.58 - (i as f32 - sweep).abs() * 0.08).max(0.0));
            f
        }
        PlayStatus::Playing | PlayStatus::Paused if s.demo => demo(s.position(), s.effect),
        PlayStatus::Playing | PlayStatus::Paused => {
            s.analyzer.as_ref().and_then(|a| a.frame.clone()).unwrap_or_default()
        }
        _ => Frame::default(),
    }
}

/// Alpha is linear even when Rune uses an sRGB texture atlas. Rows 0..11 are
/// spectra with pitch/level pairs after column 31, 12 holds falling peaks,
/// 13 the scope, 14..21 the eight waveforms and their analytic envelopes.
pub fn upload(pixels: &Pixels, frame: &Frame) {
    const ROWS: usize = HISTORY + 2 + LANES;
    let mut rgba = vec![0; WAVE_POINTS * ROWS * 4];
    let mut write = |row: usize, col: usize, value: f32| {
        rgba[(row * WAVE_POINTS + col) * 4 + 3] = (value * 255.0).round() as u8;
    };
    for (row, bands) in frame.bands.iter().chain([&frame.peaks]).enumerate() {
        for (i, &v) in bands.iter().enumerate() {
            write(row, i, v);
        }
    }
    for (i, &v) in frame.wave.iter().enumerate() {
        write(HISTORY + 1, i, 0.5 + v * 0.5);
    }
    for (row, lanes) in frame.dots.iter().enumerate() {
        for (i, &v) in lanes.iter().flatten().enumerate() {
            write(row, VIS_COLS + i, v);
        }
    }
    if let Some(bank) = &frame.traces {
        for (lane, samples) in bank.iter().enumerate() {
            for (i, z) in samples.iter().enumerate() {
                write(HISTORY + 2 + lane, i, 0.5 + z.re * 0.5);
                write(HISTORY + 2 + lane, TRACE + i, z.norm());
            }
        }
    }
    pixels.set(WAVE_POINTS as u32, ROWS as u32, rgba);
}

pub fn display(s: &State, p: &Pal, status: ShaderStatus) -> El {
    if matches!(s.play_state, PlayStatus::Playing | PlayStatus::Paused)
        && s.analyzer.as_ref().is_some_and(|a| a.failed)
    {
        return el().fill(Color::BLACK).center().child(
            text("SPECTRUM UNAVAILABLE FOR THIS FILE").font(ui(9.0, 700.0)).color(p.indicator_label),
        );
    }
    let f = frame(s);
    let mut screen = if status == ShaderStatus::Ready {
        el().fill(Color::BLACK)
    } else {
        canvas(visualizer_shape(&f.bands[0], p))
    };
    if status != ShaderStatus::Failed {
        let effect = if s.play_state == PlayStatus::Loading { Effect::Classic } else { s.effect };
        let bass = f.bands[0][..8].iter().copied().fold(0.0_f32, f32::max);
        let energy = f.bands[0].iter().sum::<f32>() / VIS_COLS as f32;
        // Keep the same atlas slot for the lifetime of the live deck, including seeks.
        let pixels = if matches!(s.play_state, PlayStatus::Playing | PlayStatus::Paused)
            && s.analyzer.as_ref().is_some_and(|a| a.frame.is_some())
        {
            s.spectrum_pixels.clone()
        } else {
            let pixels = Pixels::new();
            upload(&pixels, &f);
            pixels
        };
        let shader = ElementShader::new(&*SHADER)
            .uniform_vec4([effect as u8 as f32, f.time as f32, bass, energy])
            .uniform_vec4([if f.traces.is_some() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0])
            .texture(&pixels);
        screen = screen.shader(shader);
    }
    screen
}
