//! A small, seekable analysis window over the same local file Rune is playing.
//! Each player gets its own channels: dropping the player also cancels its worker.

use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::Decoder,
    errors::Error,
    formats::{FormatReader, SeekMode, SeekTo},
    io::MediaSourceStream,
    probe::Hint,
    units::TimeBase,
};

use crate::theme::VIS_COLS;

const FFT_SIZE: usize = 4096;
pub const WAVE_POINTS: usize = 128;
pub const HISTORY: usize = 12;
pub const LANES: usize = 8;
pub const TRACE: usize = WAVE_POINTS / 2;

/// Real and quadrature components of two cycles per frequency range.
pub type Traces = [[Complex32; TRACE]; LANES];

#[derive(Clone, Debug)]
pub struct Frame {
    pub time: f64,
    /// Most recent spectrum first, oldest at the back.
    pub bands: [[f32; VIS_COLS]; HISTORY],
    pub peaks: [f32; VIS_COLS],
    pub wave: [f32; WAVE_POINTS],
    pub traces: Option<Arc<Traces>>,
    /// Pitch on the keyboard and intensity, by display lane. Newest row first.
    pub dots: [[[f32; 2]; LANES]; HISTORY],
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            time: 0.0,
            bands: [[0.0; VIS_COLS]; HISTORY],
            peaks: [0.0; VIS_COLS],
            wave: [0.0; WAVE_POINTS],
            traces: None,
            dots: [[[0.0; 2]; LANES]; HISTORY],
        }
    }
}

pub struct Analyzer {
    request: SyncSender<(f64, bool)>,
    results: Receiver<Frame>,
    requested: Option<(f64, bool)>,
    pub frame: Option<Frame>,
    pub failed: bool,
}

impl Analyzer {
    pub fn start(path: PathBuf) -> Self {
        let (request, times) = sync_channel(1);
        let (frames, results) = sync_channel(1);
        // The extra decoder never feeds the output device or runs in a playback callback.
        let _ = std::thread::Builder::new().name("yamp-spectrum".into()).spawn(move || {
            let Some(mut audio) = AudioWindow::open(path) else { return };
            let mut fft = Spectrum::new(audio.rate);
            while let Ok((time, traces)) = times.recv() {
                let Some(samples) = audio.at(time) else { break };
                if frames.send(fft.analyze(time, samples, traces)).is_err() {
                    break;
                }
            }
        });
        Self { request, results, requested: None, frame: None, failed: false }
    }

    /// Non-blocking, with at most one buffered request and one buffered response.
    /// Return true while waiting so even a seek on pause gets a final redraw.
    pub fn update(&mut self, time: f64, traces: bool) -> bool {
        if self.failed {
            return false;
        }
        match self.results.try_recv() {
            Ok(frame) => self.frame = Some(frame),
            Err(TryRecvError::Disconnected) => {
                self.failed = true;
                self.frame = None;
                return false;
            }
            Err(TryRecvError::Empty) => {}
        }
        if self.frame.as_ref().is_some_and(|f| (time - f.time).abs() > 0.18) {
            self.frame = None;
        }
        if self.requested.is_none_or(|(t, extra)| (time - t).abs() > 0.008 || (traces && !extra))
            && self.request.try_send((time, traces)).is_ok()
        {
            self.requested = Some((time, traces));
        }
        self.frame
            .as_ref()
            .is_none_or(|f| (f.time - time).abs() > 0.008 || (traces && f.traces.is_none()))
    }
}

struct AudioWindow {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    rate: u32,
    base: TimeBase,
    start: u64,
    mono: VecDeque<f32>,
    pcm: Option<SampleBuffer<f32>>,
}

impl AudioWindow {
    fn open(path: PathBuf) -> Option<Self> {
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
            hint.with_extension(ext);
        }
        let stream = MediaSourceStream::new(Box::new(File::open(path).ok()?), Default::default());
        let format = symphonia::default::get_probe()
            .format(&hint, stream, &Default::default(), &Default::default())
            .ok()?
            .format;
        let track = format.default_track()?;
        let params = &track.codec_params;
        let rate = params.sample_rate.filter(|r| (8000..=192000).contains(r))?;
        let decoder = symphonia::default::get_codecs().make(params, &Default::default()).ok()?;
        Some(Self {
            track: track.id,
            base: params.time_base.unwrap_or(TimeBase::new(1, rate)),
            format,
            decoder,
            rate,
            start: 0,
            mono: VecDeque::with_capacity(2 * FFT_SIZE),
            pcm: None,
        })
    }

    fn at(&mut self, time: f64) -> Option<&[f32]> {
        let rate = f64::from(self.rate);
        let first = ((time * rate) as u64).saturating_sub(FFT_SIZE as u64 / 2);
        if first < self.start || first > self.start + self.rate as u64 / 2 {
            // A little pre-roll restores the Layer III bit reservoir / AAC overlap after seeks.
            let to = SeekTo::Time {
                time: (first as f64 / rate - 0.12).max(0.0).into(),
                track_id: Some(self.track),
            };
            let seek = self.format.seek(SeekMode::Accurate, to).ok()?;
            let pos = self.base.calc_time(seek.actual_ts);
            self.start = ((pos.seconds as f64 + pos.frac) * rate).round() as u64;
            self.decoder.reset();
            self.mono.clear();
        }
        while self.start + (self.mono.len() as u64) < first + FFT_SIZE as u64 {
            let packet = match self.format.next_packet() {
                Ok(packet) if packet.track_id() == self.track => packet,
                Ok(_) => continue,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    // Finish the final window with silence, retaining the decoder for repeat.
                    self.discard_before(first);
                    self.start = first;
                    self.mono.resize(FFT_SIZE, 0.0);
                    break;
                }
                Err(_) => return None,
            };
            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(Error::DecodeError(_)) => {
                    let length = self.base.calc_time(packet.dur());
                    let missing = ((length.seconds as f64 + length.frac) * rate).round() as usize;
                    self.mono.extend(std::iter::repeat_n(0.0, missing.min(FFT_SIZE)));
                    self.discard_before(first);
                    continue;
                }
                Err(_) => return None,
            };
            let spec = *decoded.spec();
            let channels = spec.channels.count();
            if channels == 0 || spec.rate != self.rate {
                return None;
            }
            if self.pcm.as_ref().is_none_or(|buf| buf.capacity() < decoded.frames() * channels) {
                self.pcm = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
            }
            let pcm = self.pcm.as_mut()?;
            pcm.copy_interleaved_ref(decoded);
            self.mono.extend(
                pcm.samples().chunks_exact(channels).map(|s| s.iter().sum::<f32>() / channels as f32),
            );
            // Discard pre-roll progressively, even for an imprecise container seek.
            self.discard_before(first);
        }
        self.discard_before(first);
        self.mono.make_contiguous().get(..FFT_SIZE)
    }

    fn discard_before(&mut self, first: u64) {
        let skip = (first.saturating_sub(self.start) as usize).min(self.mono.len());
        self.mono.drain(..skip);
        self.start += skip as u64;
    }
}

struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    filtered: Vec<Complex32>,
    bin_hz: f32,
    window: Vec<f32>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    edges: [usize; VIS_COLS + 1],
    frame: Frame,
}

impl Spectrum {
    fn new(rate: u32) -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let inverse = planner.plan_fft_inverse(FFT_SIZE);
        // Logarithmic from 35 Hz to 16 kHz, with at least one bin per band.
        let max_hz = (rate as f32 * 0.5).min(16000.0);
        let mut edge = 0;
        let edges = std::array::from_fn(|i| {
            let hz = 35.0 * (max_hz / 35.0).powf(i as f32 / VIS_COLS as f32);
            edge = (edge + 1).max((hz * FFT_SIZE as f32 / rate as f32).round() as usize);
            edge
        });
        Self {
            scratch: vec![
                Complex32::default();
                fft.get_inplace_scratch_len().max(inverse.get_inplace_scratch_len())
            ],
            inverse,
            filtered: vec![Complex32::default(); FFT_SIZE],
            bin_hz: rate as f32 / FFT_SIZE as f32,
            fft,
            window: (0..FFT_SIZE)
                .map(|i| (std::f32::consts::PI * i as f32 / FFT_SIZE as f32).sin().powi(2))
                .collect(),
            bins: vec![Complex32::default(); FFT_SIZE],
            edges,
            frame: Frame::default(),
        }
    }

    fn traces(&mut self) -> Traces {
        std::array::from_fn(|lane| {
            let first = self.edges[lane * 4];
            let end = self.edges[lane * 4 + 4];
            let peak = (first..end)
                .max_by(|&a, &b| self.bins[a].norm_sqr().total_cmp(&self.bins[b].norm_sqr()))
                .unwrap();
            // Retaining positive frequencies only gives the analytic signal.
            self.filtered.fill(Complex32::default());
            self.filtered[first..end].copy_from_slice(&self.bins[first..end]);
            self.inverse.process_with_scratch(&mut self.filtered, &mut self.scratch);
            let period = FFT_SIZE as f32 / peak.max(3) as f32;
            let center = FFT_SIZE / 2;
            let phase = self.filtered[center].arg() / std::f32::consts::TAU;
            let mut max_amp = 0.0_f32;
            let mut points: [Complex32; TRACE] = std::array::from_fn(|i| {
                let at = center as f32 + (i as f32 * 2.0 / TRACE as f32 - 1.0 - phase) * period;
                let index = (at as usize).min(FFT_SIZE - 2);
                let z = (self.filtered[index] * (1.0 - at.fract())
                    + self.filtered[index + 1] * at.fract())
                    * (2.0 / FFT_SIZE as f32);
                max_amp = max_amp.max(z.norm());
                z
            });
            let gain = ((max_amp.max(1e-6).log10() + 3.0) / 2.4).clamp(0.0, 1.0) / max_amp.max(1e-6);
            for z in &mut points {
                *z *= gain;
            }
            points
        })
    }

    fn analyze(&mut self, time: f64, samples: &[f32], traces: bool) -> Frame {
        for ((bin, &x), &hann) in self.bins.iter_mut().zip(samples).zip(&self.window) {
            *bin = Complex32::new(x * hann, 0.0);
        }
        self.fft.process_with_scratch(&mut self.bins, &mut self.scratch);
        let dt = (time - self.frame.time) as f32;
        if !(0.0..0.18).contains(&dt) {
            self.frame = Frame::default();
        }
        let extra = traces.then(|| Arc::new(self.traces()));
        let frame = &mut self.frame;
        frame.traces = extra;
        frame.time = time;
        let previous = frame.dots[0];
        if dt != 0.0 {
            frame.bands.rotate_right(1);
            frame.dots.rotate_right(1);
        }
        let mut candidates = [[0.0_f32; 2]; VIS_COLS];
        for (i, range) in self.edges.windows(2).enumerate() {
            let mut energy = 0.0;
            let mut bin = range[0];
            let mut power = 0.0;
            for j in range[0]..range[1] {
                let value = self.bins[j].norm_sqr();
                energy += value;
                if value > power {
                    bin = j;
                    power = value;
                }
            }
            // Hann power compensation and a mild high-frequency lift for the display only.
            let rms = (energy * (16.0 / 3.0)).sqrt() / FFT_SIZE as f32;
            let db = 20.0 * rms.max(1e-6).log10() + 10.0 * i as f32 / VIS_COLS as f32;
            let level = ((db + 57.0) / 48.0).clamp(0.0, 1.0);
            let elapsed = dt.clamp(0.008, 0.18);
            frame.bands[0][i] = level.max(frame.bands[1][i] - elapsed * 2.8);
            frame.peaks[i] = level.max(frame.peaks[i] - elapsed * 0.62);
            // One local maximum per band, on a C1..B7 logarithmic keyboard.
            let left = self.bins[bin - 1].norm_sqr();
            let right = self.bins[bin + 1].norm_sqr();
            if level > 0.05 && power > left && power >= right {
                // Parabolic interpolation helps distinguish adjacent bass notes.
                let correction = 0.5 * (right - left) / ((power - left) + (power - right));
                let key = 45.0 + 12.0 * ((bin as f32 + correction) * self.bin_hz / 440.0).log2();
                if (0.0..84.0).contains(&key) {
                    candidates[i] = [(key.round().min(83.0) + 0.5) / 84.0, level];
                }
            }
        }
        candidates.sort_unstable_by(|a, b| b[1].total_cmp(&a[1]));
        // Keep nearby peaks on the same row as their loudness changes.
        frame.dots[0] = [[0.0; 2]; LANES];
        for &dot in candidates.iter().take(LANES).filter(|d| d[1] > 0.05) {
            let lane = (0..LANES)
                .filter(|&j| frame.dots[0][j][1] == 0.0)
                .min_by_key(|&j| {
                    if previous[j][1] > 0.0 {
                        ((previous[j][0] - dot[0]).abs() * 84.0).round() as u32
                    } else {
                        4
                    }
                })
                .unwrap();
            frame.dots[0][lane] = dot;
        }
        // Trigger the scope on a rising zero crossing near the centre of the FFT window.
        let start = (1024..2048).find(|&i| samples[i - 1] <= 0.0 && samples[i] > 0.0).unwrap_or(1536);
        for (y, chunk) in frame.wave.iter_mut().zip(samples[start..].as_chunks::<8>().0) {
            *y = (chunk.iter().sum::<f32>() * 0.32).tanh();
        }
        frame.clone()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::f32::consts::TAU;
    use std::time::Duration;

    const RATE: u32 = 44100;

    fn tone(hz: f32, i: usize) -> f32 {
        0.2 * (TAU * hz * i as f32 / RATE as f32).sin()
    }

    fn loudest(frame: &Frame) -> usize {
        let bands = &frame.bands[0];
        (0..VIS_COLS).max_by(|&a, &b| bands[a].total_cmp(&bands[b])).unwrap()
    }

    #[test]
    fn tracker_separates_ranges_and_dots_follow_spectral_peaks() {
        let mut fft = Spectrum::new(RATE);
        for lane in 0..LANES {
            let bin = (fft.edges[4 * lane] + fft.edges[4 * lane + 4]) / 2;
            let samples: Vec<_> = (0..FFT_SIZE).map(|i| tone(bin as f32 * fft.bin_hz, i)).collect();
            let frame = fft.analyze(lane as f64, &samples, true);
            for (i, wave) in frame.traces.unwrap().iter().enumerate() {
                let peak = wave.iter().map(|z| z.norm()).fold(0.0, f32::max);
                assert_eq!(peak > 0.1, i == lane, "input {lane}, output {i}: {peak}");
            }
        }
        let a4: Vec<_> = (0..FFT_SIZE).map(|i| tone(440.0, i)).collect();
        let a = fft.analyze(8.0, &a4, false);
        assert!(a.traces.is_none());
        assert_eq!((a.dots[0][0][0] * 84.0).floor(), 45.0);
        assert!(a.dots[0][0][1] > 0.7);
        let quiet = [0.0; FFT_SIZE];
        let b = fft.analyze(8.03, &quiet, true);
        assert_eq!(b.dots[1], a.dots[0]);
        assert!(b.traces.unwrap().iter().flatten().all(|z| z.norm() == 0.0));
        assert_eq!(fft.analyze(0.0, &quiet, false).dots, Frame::default().dots);
    }

    #[test]
    fn reports_silence_low_and_high_tones_and_decaying_peaks() {
        let mut fft = Spectrum::new(RATE);
        let quiet = [0.0; FFT_SIZE];
        let silent = fft.analyze(0.0, &quiet, true);
        assert_eq!(silent.bands[0], [0.0; VIS_COLS]);
        assert_eq!(silent.wave, [0.0; WAVE_POINTS]);

        for (start, hz, region) in [(0.5, 86.0, 0..8), (1.0, 6000.0, 24..32)] {
            let samples: Vec<_> = (0..FFT_SIZE).map(|i| tone(hz, i)).collect();
            let f = fft.analyze(start, &samples, true);
            let i = loudest(&f);
            assert!(region.contains(&i), "{hz} Hz peaked in band {i}");
            assert!(f.bands[0][i] > 0.7);
            assert!(f.bands[1].iter().all(|v| *v == 0.0), "seek clears history");
            let decay = fft.analyze(start + 0.033, &quiet, false);
            assert_eq!(decay.bands[1], f.bands[0]);
            assert!(decay.peaks[i] > decay.bands[0][i] && decay.peaks[i] < f.bands[0][i]);
        }
    }

    pub fn tone_file(tag: &str) -> PathBuf {
        // Two seconds of test tones, no device or media library required.
        let path = std::env::temp_dir().join(format!("yamp-{tag}-{}.wav", std::process::id()));
        let length = RATE * 4;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + length).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(RATE.to_le_bytes());
        wav.extend((RATE * 2).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(length.to_le_bytes());
        for hz in [86.0, 6000.0] {
            for i in 0..RATE {
                wav.extend(((tone(hz, i as usize) * 32767.0) as i16).to_le_bytes());
            }
        }
        std::fs::write(&path, wav).unwrap();
        path
    }

    #[test]
    fn background_worker_follows_seeks_and_rewinds_after_eof() {
        let path = tone_file("analysis");
        let analyzer = Analyzer::start(path.clone());
        for time in [0.0, 0.033, 0.066, 1.65, 1.99, 0.0, 0.42] {
            analyzer.request.send((time, true)).unwrap();
            let frame = analyzer.results.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(frame.time, time);
            assert_eq!(loudest(&frame) < 8, time < 1.0);
            assert!(frame.wave.iter().any(|v| v.abs() > 0.01));
        }
        drop(analyzer);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "requires a directory of local audio fixtures in YAMP_TEST_AUDIO"]
    fn local_audio_formats() {
        let folder = std::env::var_os("YAMP_TEST_AUDIO")
            .expect("set YAMP_TEST_AUDIO to a directory of local audio fixtures");
        let mut count = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if !matches!(path.extension().and_then(|e| e.to_str()), Some("m4a" | "mp3" | "flac" | "aac"))
            {
                continue;
            }
            let mut audio = AudioWindow::open(path).expect("open fixture");
            let mut fft = Spectrum::new(audio.rate);
            let mut loudest = 0.0_f32;
            for time in [0.0, 0.1, 0.2, 5.2, 3.1, 3.13, 3.16, 0.0] {
                let frame = fft.analyze(time, audio.at(time).expect("decode and seek"), true);
                for v in frame.bands[0] {
                    assert!((0.0..=1.0).contains(&v));
                    loudest = loudest.max(v);
                }
            }
            assert!(loudest > 0.01, "no signal from fixture {count}");
            count += 1;
        }
        assert_ne!(count, 0);
        eprintln!("Verified {count} local audio fixtures");
    }
}
