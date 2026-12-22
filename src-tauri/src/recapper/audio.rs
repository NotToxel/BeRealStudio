use anyhow::{Context, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream,
    meta::MetadataOptions, probe::Hint,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioAnalysis {
    pub title: Option<String>,
    pub duration: f64,
    pub sample_rate: u32,
    pub channels: u32,
    pub waveform: Vec<WaveformBin>,
    pub bpm: Option<u16>,
    #[serde(default)]
    pub beat_confidence: Option<f32>,
    #[serde(default)]
    pub main_start: Option<f64>,
    #[serde(default)]
    pub main_end: Option<f64>,
    #[serde(default)]
    pub beats: Vec<f64>,
    #[serde(default)]
    pub beat_levels: Vec<f32>,
    #[serde(default)]
    pub downbeats: Vec<f64>,
    #[serde(default)]
    pub beat_detector: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveformBin {
    pub min: f32,
    pub max: f32,
    pub rms: f32,
}

/// Decode the track into signed peaks and RMS levels on a fixed full-scale axis.
pub fn analyze_audio(path: &Path, buckets: usize) -> Result<AudioAnalysis> {
    decode_audio(path, buckets, true, |_, _, _| {}).map(|(analysis, _, _)| analysis)
}

/// Other pacing modes need amplitude and duration only, without spectral or tempo analysis.
pub fn read_waveform(path: &Path, buckets: usize) -> Result<AudioAnalysis> {
    decode_audio(path, buckets, false, |_, _, _| {}).map(|(analysis, _, _)| analysis)
}

pub(super) fn decode_audio(
    path: &Path, buckets: usize, detect_beats: bool, mut on_pcm: impl FnMut(u32, &[f32], Option<u64>),
) -> Result<(AudioAnalysis, Vec<f32>, f64)> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("Cannot open audio file: {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let meta_opts = MetadataOptions::default();
    let fmt_opts = FormatOptions::default();

    let mut probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .context("Unsupported audio format. Supported: MP3, WAV, M4A, AAC, FLAC, OGG")?;

    let mut format = probed.format;
    let read_title = |rev: &symphonia::core::meta::MetadataRevision| {
        rev.tags().iter().find(|t| t.std_key == Some(symphonia::core::meta::StandardTagKey::TrackTitle))
            .map(|t| t.value.to_string()).filter(|s| !s.trim().is_empty())
    };
    let title = probed.metadata.get().and_then(|meta| meta.current().and_then(read_title))
        .or_else(|| format.metadata().current().and_then(read_title));
    let track = format
        .tracks()
        .first()
        .context("No audio tracks found")?
        .clone();
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100).max(1);
    let channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u32)
        .unwrap_or(2)
        .max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("Could not create audio decoder")?;

    let bucket_count = buckets.clamp(30, 500);
    let block_frames = (sample_rate / 100).max(1) as usize;
    let mut samples: Option<SampleBuffer<f32>> = None;
    let mut waveform = Waveform::default();
    let mut block = SampleWindow::default();
    let mut levels: Vec<f32> = Vec::new();
    let mut onsets = detect_beats.then(|| OnsetDetector::new(sample_rate));
    let mut mono = Vec::new();
    let mut block_position = 0;
    let mut total_frames = 0u64;
    let mut packet_count = 0u64;
    const MAX_PACKETS: u64 = 2_000_000; // Guard against malicious infinite streams

    loop {
        packet_count += 1;
        if packet_count > MAX_PACKETS {
            break;
        }

        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(e) => return Err(e.into()),
        };

        if packet.track_id() != track.id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(buf_ref) => {
                total_frames += buf_ref.frames() as u64;

                let channel_count = buf_ref.spec().channels.count().max(1);
                let capacity = buf_ref.capacity() * channel_count;
                if samples
                    .as_ref()
                    .is_none_or(|buffer| buffer.capacity() < capacity)
                {
                    samples = Some(SampleBuffer::new(
                        buf_ref.capacity() as u64,
                        *buf_ref.spec(),
                    ));
                }
                let samples = samples.as_mut().expect("sample buffer allocated");
                samples.copy_interleaved_ref(buf_ref);
                mono.clear();
                mono.reserve(samples.samples().len() / channel_count);
                for frame in samples.samples().chunks_exact(channel_count) {
                    let mut sum = 0.0f32;
                    for &sample in frame {
                        block.add(sample);
                        sum += if sample.is_finite() { sample } else { 0.0 };
                    }
                    mono.push(sum / channel_count as f32);
                    block_position += 1;
                    if block_position == block_frames {
                        levels.push(block.rms());
                        waveform.push(std::mem::take(&mut block));
                        block_position = 0;
                    }
                }
                if let Some(detector) = &mut onsets {
                    detector.push(&mono);
                    on_pcm(sample_rate, &mono, track.codec_params.n_frames);
                }
            }
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }

    let duration = (total_frames as f64 / sample_rate as f64).max(0.0);
    if !duration.is_finite() {
        anyhow::bail!("Audio file reported non-finite or invalid duration");
    }

    if block_position > 0 {
        levels.push(block.rms());
        waveform.push(block);
    }
    let waveform = waveform.finish(bucket_count);
    let level_rate = sample_rate as f64 / block_frames as f64;
    let tempo = onsets.map(|detector| {
        let (flux, onset_rate) = detector.finish();
        analyze_tempo(&flux, &levels, onset_rate, level_rate, duration)
    }).unwrap_or_default();

    Ok((AudioAnalysis {
        title,
        duration,
        sample_rate,
        channels,
        waveform,
        bpm: tempo.bpm,
        beat_confidence: tempo.confidence,
        main_start: tempo.main_start,
        main_end: tempo.main_end,
        beats: tempo.beats,
        beat_levels: tempo.beat_levels,
        downbeats: Vec::new(),
        beat_detector: tempo.bpm.map(|_| "Studio".into()),
    }, levels, level_rate))
}

/// Spectral-flux onset detector. Audio is analysed in Hann-windowed frames
/// centred on the track's 10 ms time grid so flux peaks line up with onsets.
struct OnsetDetector {
    sample_rate: u32,
    window: usize,
    hop: usize,
    buffer: Vec<f32>,
    frame_index: usize,
    window_fn: Vec<f32>,
    fft: Arc<dyn rustfft::Fft<f32>>,
    fft_buf: Vec<Complex<f32>>,
    previous: Vec<f32>,
    flux: Vec<f32>,
}

impl OnsetDetector {
    fn new(sample_rate: u32) -> Self {
        let hop = ((sample_rate as f64) / 100.0).round().max(1.0) as usize;
        let target = (sample_rate as f32 * 0.032).ceil() as u32;
        let window = target.next_power_of_two().clamp(256, 2048) as usize;
        let window_fn: Vec<f32> = (0..window)
            .map(|i| {
                let phase = std::f32::consts::TAU * i as f32 / window as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        let fft = FftPlanner::<f32>::new().plan_fft_forward(window);
        Self {
            sample_rate,
            window,
            hop,
            // Leading zeros centre frame 0 on the start of the track.
            buffer: vec![0.0; window / 2],
            frame_index: 0,
            window_fn,
            fft,
            fft_buf: vec![Complex::default(); window],
            previous: vec![0.0; window / 2 + 1],
            flux: Vec::new(),
        }
    }

    fn push(&mut self, mono: &[f32]) {
        self.buffer.extend_from_slice(mono);
        while self.buffer.len() >= self.window {
            self.process_frame();
            self.buffer.drain(..self.hop);
        }
    }

    fn process_frame(&mut self) {
        for (out, (sample, window)) in self
            .fft_buf
            .iter_mut()
            .zip(self.buffer[..self.window].iter().zip(&self.window_fn))
        {
            *out = Complex::new(sample * window, 0.0);
        }
        self.fft.process(&mut self.fft_buf);

        let mut flux = 0.0f32;
        for bin in 1..=self.window / 2 {
            let magnitude = self.fft_buf[bin].norm();
            // Log compression keeps quiet percussion visible under loud bass.
            let compressed = (1.0 + magnitude).ln();
            let rise = compressed - self.previous[bin];
            if self.frame_index > 0 && rise > 0.0 {
                flux += rise;
            }
            self.previous[bin] = compressed;
        }
        self.flux.push(flux);
        self.frame_index += 1;
    }

    fn finish(mut self) -> (Vec<f32>, f64) {
        // Zero-pad the tail so onsets near the end are still centred properly.
        self.buffer.extend(std::iter::repeat_n(0.0, self.window));
        while self.buffer.len() >= self.window {
            self.process_frame();
            self.buffer.drain(..self.hop);
        }
        let rate = self.sample_rate as f64 / self.hop as f64;
        (self.flux, rate)
    }
}

#[derive(Debug, Clone, Default)]
struct TempoAnalysis {
    bpm: Option<u16>,
    confidence: Option<f32>,
    main_start: Option<f64>,
    main_end: Option<f64>,
    beats: Vec<f64>,
    beat_levels: Vec<f32>,
}

const MIN_TEMPO_CONFIDENCE: f32 = 0.12;
/// Doubling the tempo is only accepted when the off-beat onsets are nearly as
/// strong as the main beats. A song at ~97 BPM with softer eighth-note hats
/// should stay at 97 BPM instead of turning into 194 BPM "double time".
const MIN_DOUBLE_TIME_OFFBEAT_RATIO: f32 = 0.75;

fn analyze_tempo(
    flux: &[f32],
    levels: &[f32],
    onset_rate: f64,
    level_rate: f64,
    duration: f64,
) -> TempoAnalysis {
    let Some((main_start, main_end)) = active_region(levels, level_rate) else {
        return TempoAnalysis::default();
    };
    let mut result = TempoAnalysis {
        main_start: Some(main_start),
        main_end: Some(main_end),
        ..Default::default()
    };

    let start_frame = ((main_start * onset_rate).floor() as usize).min(flux.len());
    let end_frame = ((main_end * onset_rate).ceil() as usize).min(flux.len());
    if end_frame <= start_frame {
        return result;
    }
    let Some(tempo) = estimate_tempo(&flux[start_frame..end_frame], onset_rate) else {
        return result;
    };
    result.confidence = Some(tempo.confidence);
    if tempo.confidence < MIN_TEMPO_CONFIDENCE {
        return result;
    }

    let beat_frames = track_beats(&flux[start_frame..end_frame], tempo.period_frames);
    if beat_frames.len() < 4 {
        return result;
    }
    let beats: Vec<f64> = beat_frames
        .into_iter()
        .map(|frame| ((start_frame + frame) as f64 / onset_rate).clamp(0.0, duration))
        .collect();
    result.beat_levels = beat_energy_levels(&beats, levels, level_rate);
    result.beats = beats;
    result.bpm = Some(tempo.bpm.round().clamp(1.0, 999.0) as u16);
    result
}

/// Locate the main musical body of the track, trimming silent or quiet intros
/// and outros. Uses a 1 second smoothed RMS envelope and a threshold relative
/// to the loudest part of the track.
fn active_region(levels: &[f32], level_rate: f64) -> Option<(f64, f64)> {
    if levels.is_empty() || !level_rate.is_finite() || level_rate <= 0.0 {
        return None;
    }
    let radius = ((level_rate * 0.5).round() as usize).max(1);
    let mut prefix = Vec::with_capacity(levels.len() + 1);
    prefix.push(0.0f64);
    for &level in levels {
        let value = if level.is_finite() { f64::from(level.max(0.0)) } else { 0.0 };
        prefix.push(prefix.last().copied().unwrap_or(0.0) + value);
    }
    let smoothed: Vec<f32> = (0..levels.len())
        .map(|i| {
            let start = i.saturating_sub(radius);
            let end = (i + radius + 1).min(levels.len());
            ((prefix[end] - prefix[start]) / (end - start) as f64) as f32
        })
        .collect();
    let mut sorted = smoothed.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let reference = sorted[((sorted.len().saturating_sub(1)) as f64 * 0.9).round() as usize];
    if !(reference > 1e-5) {
        return None;
    }
    let threshold = reference * 0.15;
    let first = smoothed.iter().position(|&value| value >= threshold)?;
    let last = smoothed.iter().rposition(|&value| value >= threshold)?;
    let start = first as f64 / level_rate;
    let end = (last + 1) as f64 / level_rate;
    (end > start).then_some((start, end))
}

struct TempoEstimate {
    bpm: f64,
    period_frames: f64,
    confidence: f32,
}

/// Estimate a single global tempo for the main section using a harmonic comb
/// over the autocorrelation of the onset envelope, with a broad prior around
/// 120 BPM to resolve half/double-time ambiguity.
fn estimate_tempo(onset: &[f32], frame_rate: f64) -> Option<TempoEstimate> {
    const MIN_SECONDS: f64 = 8.0;
    let length = onset.len();
    if !frame_rate.is_finite() || frame_rate <= 0.0 {
        return None;
    }
    if (length as f64) < MIN_SECONDS * frame_rate {
        return None;
    }
    // Onsets are quantised to the 10 ms frame grid, so a tempo whose period is
    // not an integer number of frames alternates between neighbouring frame
    // gaps. A tiny Gaussian blur keeps those beats aligned for the correlation.
    const SMOOTH_RADIUS: isize = 3;
    const SMOOTH_SIGMA: f32 = 1.0;
    let kernel: Vec<f32> = (-SMOOTH_RADIUS..=SMOOTH_RADIUS)
        .map(|offset| (-0.5 * (offset as f32 / SMOOTH_SIGMA).powi(2)).exp())
        .collect();
    let kernel_sum: f32 = kernel.iter().sum();
    let smoothed: Vec<f32> = (0..length)
        .map(|index| {
            let mut sum = 0.0f32;
            for (kernel_index, &weight) in kernel.iter().enumerate() {
                let source = index as isize + kernel_index as isize - SMOOTH_RADIUS;
                if source >= 0 && (source as usize) < length {
                    sum += onset[source as usize] * weight;
                }
            }
            sum / kernel_sum
        })
        .collect();
    let mean = smoothed.iter().sum::<f32>() / length as f32;
    let centered: Vec<f32> = smoothed.iter().map(|value| value - mean).collect();
    let max_search_lag = ((60.0 / 60.0) * frame_rate).round() as usize;
    let max_lag = (max_search_lag * 4).min(length / 2);
    if max_lag < 4 {
        return None;
    }
    let correlation = autocorrelation(&centered, max_lag);
    let min_lag = ((60.0 / 200.0) * frame_rate).round().max(1.0) as usize;
    let max_lag_search = max_search_lag.min(max_lag);
    if min_lag >= max_lag_search {
        return None;
    }

    let comb_weights = [1.0f32, 0.6, 0.4, 0.3];
    // Fractional lag sampling lets the comb follow tempos whose beat period is
    // not an integer number of 10 ms onset frames.
    let comb_score = |lag: f64| -> Option<f32> {
        let mut score = 0.0f32;
        let mut weight_sum = 0.0f32;
        for (harmonic, weight) in comb_weights.iter().enumerate() {
            let index = (harmonic + 1) as f64 * lag;
            if index < 1.0 || index > max_lag as f64 {
                break;
            }
            let low = index.floor() as usize;
            let high = (low + 1).min(max_lag);
            let fraction = (index - low as f64) as f32;
            let value = correlation[low] * (1.0 - fraction) + correlation[high] * fraction;
            score += weight * value.max(0.0);
            weight_sum += weight;
        }
        (weight_sum > 0.0).then_some(score / weight_sum)
    };

    let mut best: Option<(usize, f32)> = None; // lag, weighted score
    for lag in min_lag..=max_lag_search {
        let Some(raw) = comb_score(lag as f64) else { continue };
        let bpm = 60.0 * frame_rate / lag as f64;
        let prior = (-0.5 * ((bpm / 120.0).log2() / 0.75).powi(2)).exp() as f32;
        let weighted = raw * prior;
        if best.is_none_or(|(_, score)| weighted > score) {
            best = Some((lag, weighted));
        }
    }
    let (best_lag, _) = best?;

    // Refine the period to sub-frame precision so it holds across a long track.
    let mut period_frames = best_lag as f64;
    let mut best_raw = comb_score(period_frames).unwrap_or(0.0);
    let lowest = (best_lag as f64 - 1.0).max(min_lag as f64);
    let highest = (best_lag as f64 + 1.0).min(max_lag_search as f64);
    let mut candidate = lowest;
    while candidate <= highest + 1e-9 {
        if let Some(raw) = comb_score(candidate) {
            if raw > best_raw {
                best_raw = raw;
                period_frames = candidate;
            }
        }
        candidate += 0.025;
    }

    // A fast pulse track can score its half-time period just as strongly because
    // every multiple of the period correlates. Prefer the faster tempo when its
    // sub-beat comb is nearly as strong, while keeping the slower tempo when
    // off-beat subdivisions are genuinely weaker (as in alternating accents).
    let min_period = 60.0 * frame_rate / 200.0;
    let double_center = period_frames / 2.0;
    if double_center >= min_period {
        let lowest = (double_center - 0.5).max(min_period);
        let highest = (double_center + 0.5).min(max_lag_search as f64);
        let mut double_period = double_center;
        let mut double_raw = comb_score(double_center).unwrap_or(0.0);
        let mut scan = lowest;
        while scan <= highest + 1e-9 {
            if let Some(raw) = comb_score(scan) {
                if raw > double_raw {
                    double_raw = raw;
                    double_period = scan;
                }
            }
            scan += 0.025;
        }
        if double_raw >= best_raw * 0.89 && allows_double_time(onset, period_frames) {
            period_frames = double_period;
            best_raw = double_raw;
        }
    }

    if best_raw < MIN_TEMPO_CONFIDENCE {
        return None;
    }
    if !(period_frames > 0.0) || !period_frames.is_finite() {
        return None;
    }
    Some(TempoEstimate {
        bpm: 60.0 * frame_rate / period_frames,
        period_frames,
        confidence: best_raw.clamp(0.0, 1.0),
    })
}

/// Check whether the slower candidate's half-beat positions carry onsets
/// about as strong as its beat positions. If they are noticeably weaker, the
/// slower tempo is the real pulse and doubling would create double-time cuts.
fn allows_double_time(onset: &[f32], slow_period_frames: f64) -> bool {
    let beats = track_beats(onset, slow_period_frames);
    if beats.len() < 4 {
        return true;
    }
    let mut beat_strength = 0.0f32;
    let mut offbeat_strength = 0.0f32;
    let mut pairs = 0usize;
    for pair in beats.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if end <= start {
            continue;
        }
        let midpoint = (start + end) / 2;
        beat_strength += local_onset_peak(onset, start, 3);
        offbeat_strength += local_onset_peak(onset, midpoint, 3);
        pairs += 1;
    }
    if pairs < 3 || !(beat_strength > 1e-9) {
        return true;
    }
    offbeat_strength / beat_strength >= MIN_DOUBLE_TIME_OFFBEAT_RATIO
}

fn local_onset_peak(onset: &[f32], center: usize, radius: usize) -> f32 {
    if onset.is_empty() {
        return 0.0;
    }
    let start = center.saturating_sub(radius);
    let end = center.saturating_add(radius + 1).min(onset.len());
    onset[start..end]
        .iter()
        .fold(0.0f32, |peak, &value| {
            if value.is_finite() {
                peak.max(value.max(0.0))
            } else {
                peak
            }
        })
}

fn autocorrelation(centered: &[f32], max_lag: usize) -> Vec<f32> {
    let n = centered.len();
    let mut prefix = Vec::with_capacity(n + 1);
    prefix.push(0.0f64);
    for &value in centered {
        prefix.push(prefix.last().copied().unwrap_or(0.0) + f64::from(value) * f64::from(value));
    }
    let mut result = vec![0.0f32; max_lag + 1];
    for (lag, slot) in result.iter_mut().enumerate().skip(1) {
        if lag >= n {
            break;
        }
        let len = n - lag;
        let mut dot = 0.0f64;
        for i in 0..len {
            dot += f64::from(centered[i]) * f64::from(centered[i + lag]);
        }
        let energy_a = prefix[len];
        let energy_b = prefix[n] - prefix[lag];
        let denominator = (energy_a * energy_b).sqrt();
        *slot = if denominator > 1e-12 {
            (dot / denominator) as f32
        } else {
            0.0
        };
    }
    result
}

/// Dynamic-programming beat tracker (Ellis-style). Finds the best chain of
/// onset peaks whose intervals stay close to the global period.
fn track_beats(onset: &[f32], period_frames: f64) -> Vec<usize> {
    let n = onset.len();
    if n == 0 || !period_frames.is_finite() || period_frames <= 1.0 {
        return Vec::new();
    }
    let mean = onset.iter().sum::<f32>() / n as f32;
    let variance = onset
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f32>()
        / n as f32;
    let deviation = variance.sqrt().max(1e-6);
    let strength: Vec<f32> = onset
        .iter()
        .map(|value| ((value - mean) / deviation).max(0.0))
        .collect();

    let tightness = 100.0f32;
    let min_step = (period_frames * 0.5).max(1.0);
    let max_step = (period_frames * 2.0).max(1.0);
    let mut score = vec![0.0f32; n];
    let mut previous = vec![-1i32; n];

    for t in 0..n {
        // Starting a new chain here scores zero before the local onset is added.
        let mut best_previous_score = 0.0f32;
        let mut best_previous = -1i32;
        let lowest = if t as f64 > max_step {
            t - max_step.ceil() as usize
        } else {
            0
        };
        for p in lowest..t {
            let interval = (t - p) as f64;
            if interval < min_step - 0.5 || interval > max_step + 0.5 {
                continue;
            }
            let ratio = (interval / period_frames).ln() as f32;
            let candidate = score[p] - tightness * ratio * ratio;
            if candidate > best_previous_score {
                best_previous_score = candidate;
                best_previous = p as i32;
            }
        }
        score[t] = strength[t] + best_previous_score;
        previous[t] = best_previous;
    }

    let tail = n.saturating_sub((period_frames * 1.5).ceil() as usize);
    let last = (tail..n)
        .max_by(|&a, &b| score[a].partial_cmp(&score[b]).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(n - 1);
    let mut frames = Vec::new();
    let mut cursor = last as i32;
    while cursor >= 0 {
        frames.push(cursor as usize);
        cursor = previous[cursor as usize];
    }
    frames.reverse();
    frames
}

/// Average energy of each beat interval, expressed in dB and normalised to
/// 0..1 relative to the loudest beat (bottom 24 dB range).
pub(super) fn beat_energy_levels(beats: &[f64], levels: &[f32], level_rate: f64) -> Vec<f32> {
    if beats.is_empty() || levels.is_empty() || level_rate <= 0.0 {
        return Vec::new();
    }
    let mut raw = Vec::with_capacity(beats.len());
    for (index, &beat) in beats.iter().enumerate() {
        let end = beats
            .get(index + 1)
            .copied()
            .unwrap_or((beat + 60.0 / 120.0).min(levels.len() as f64 / level_rate));
        let start_index = ((beat * level_rate).round() as usize).min(levels.len());
        let end_index = ((end * level_rate).round() as usize)
            .max(start_index + 1)
            .min(levels.len());
        if start_index >= end_index {
            raw.push(0.0f32);
            continue;
        }
        let slice = &levels[start_index..end_index];
        let mean_square = slice
            .iter()
            .map(|&value| f64::from(value.max(0.0)) * f64::from(value.max(0.0)))
            .sum::<f64>()
            / slice.len() as f64;
        raw.push(mean_square.sqrt() as f32);
    }
    let loudest_db = raw
        .iter()
        .map(|&value| 20.0 * f64::from(value.max(1e-6)).log10())
        .fold(f64::MIN, f64::max);
    let floor_db = loudest_db - 24.0;
    raw.into_iter()
        .map(|value| {
            let db = 20.0 * f64::from(value.max(1e-6)).log10();
            (((db - floor_db) / 24.0).clamp(0.0, 1.0)) as f32
        })
        .collect()
}

#[derive(Clone, Copy)]
struct SampleWindow {
    min: f32,
    max: f32,
    square_sum: f64,
    samples: u64,
}

impl Default for SampleWindow {
    fn default() -> Self {
        Self {
            min: 1.0,
            max: -1.0,
            square_sum: 0.0,
            samples: 0,
        }
    }
}

impl SampleWindow {
    fn add(&mut self, sample: f32) {
        let sample = if sample.is_nan() {
            0.0
        } else {
            sample.clamp(-1.0, 1.0)
        };
        self.min = self.min.min(sample);
        self.max = self.max.max(sample);
        self.square_sum += f64::from(sample) * f64::from(sample);
        self.samples += 1;
    }

    fn merge(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
            square_sum: self.square_sum + other.square_sum,
            samples: self.samples + other.samples,
        }
    }

    fn rms(self) -> f32 {
        (self.square_sum / self.samples.max(1) as f64).sqrt() as f32
    }
}

struct Waveform {
    windows: Vec<SampleWindow>,
    blocks_per_window: usize,
    pending_blocks: usize,
    pending: SampleWindow,
}

impl Default for Waveform {
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            blocks_per_window: 1,
            pending_blocks: 0,
            pending: SampleWindow::default(),
        }
    }
}

impl Waveform {
    fn push(&mut self, block: SampleWindow) {
        self.pending = self.pending.merge(block);
        self.pending_blocks += 1;
        if self.pending_blocks != self.blocks_per_window {
            return;
        }

        self.windows.push(std::mem::take(&mut self.pending));
        self.pending_blocks = 0;

        // Combine equal-width time windows as needed to bound memory on long tracks.
        if self.windows.len() == 32_768 {
            for i in 0..self.windows.len() / 2 {
                self.windows[i] = self.windows[i * 2].merge(self.windows[i * 2 + 1]);
            }
            self.windows.truncate(self.windows.len() / 2);
            self.blocks_per_window *= 2;
        }
    }

    fn finish(mut self, count: usize) -> Vec<WaveformBin> {
        if self.pending_blocks > 0 {
            self.windows.push(self.pending);
        }
        let count = count.min(self.windows.len());
        (0..count)
            .map(|i| {
                let start = i * self.windows.len() / count;
                let end = (i + 1) * self.windows.len() / count;
                let bin = self.windows[start..end]
                    .iter()
                    .copied()
                    .fold(SampleWindow::default(), SampleWindow::merge);
                WaveformBin {
                    min: bin.min,
                    max: bin.max,
                    rms: bin.rms(),
                }
            })
            .collect()
    }
}

/// Load an audio file and return its duration in seconds.
/// Supports: MP3, WAV, M4A, AAC, FLAC, OGG via Symphonia.
pub fn get_audio_duration(path: &Path) -> Result<f64> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("Cannot open audio file: {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let meta_opts = MetadataOptions::default();
    let fmt_opts = FormatOptions::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .context("Unsupported audio format. Supported: MP3, WAV, M4A, AAC, FLAC, OGG")?;

    let format = probed.format;

    // Try to get duration from track metadata first (faster)
    if let Some(track) = format.tracks().first() {
        let params = &track.codec_params;
        if let (Some(n_frames), Some(sample_rate)) = (params.n_frames, params.sample_rate) {
            if sample_rate > 0 {
                return Ok(n_frames as f64 / sample_rate as f64);
            }
        }
        // Try time base
        if let Some(tb) = params.time_base {
            if let Some(dur) = track.codec_params.n_frames {
                let secs = dur as f64 * tb.numer as f64 / tb.denom as f64;
                if secs > 0.0 {
                    return Ok(secs);
                }
            }
        }
    }

    // Fallback: decode entire file to count frames
    decode_for_duration(format)
}

fn decode_for_duration(mut format: Box<dyn symphonia::core::formats::FormatReader>) -> Result<f64> {
    let track = format
        .tracks()
        .first()
        .context("No audio tracks found")?
        .clone();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("Could not create audio decoder")?;

    let mut total_frames = 0u64;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(e) => return Err(e.into()),
        };

        if packet.track_id() != track.id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                total_frames += decoded.frames() as u64;
            }
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }

    Ok(total_frames as f64 / sample_rate as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pulse_envelope(length: usize, period_frames: f64, amplitude: f32) -> Vec<f32> {
        let mut envelope = vec![0.0f32; length];
        let mut time = 0.0;
        while time < length as f64 {
            let index = time.round() as usize;
            if index < length {
                envelope[index] = amplitude;
            }
            time += period_frames;
        }
        envelope
    }

    #[test]
    fn estimates_tempo_from_a_regular_pulse_and_rejects_silence() {
        let silence = vec![0.0f32; 1_000];
        assert!(estimate_tempo(&silence, 100.0).is_none());
        for bpm in [75.0, 90.0, 120.0, 128.0, 174.0] {
            let envelope = pulse_envelope(1_500, 100.0 * 60.0 / bpm, 1.0);
            let tempo = estimate_tempo(&envelope, 100.0).unwrap();
            assert!((tempo.bpm - bpm).abs() < 1.5, "expected {bpm}, got {}", tempo.bpm);
            assert!(tempo.confidence > 0.4, "confidence {}", tempo.confidence);
        }
    }

    #[test]
    fn rejects_non_rhythmic_noise() {
        let mut state = 0x1234_5678u32;
        let noise: Vec<f32> = (0..2_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state as f32 / u32::MAX as f32) * 0.5
            })
            .collect();
        assert!(estimate_tempo(&noise, 100.0).is_none());
    }

    #[test]
    fn estimates_tempo_from_a_weak_offbeat_pattern_without_doubling() {
        let mut envelope = vec![0.0f32; 1_500];
        // 90 BPM quarter notes with softer eighth-note hats.
        let mut time = 0.0f64;
        let mut index = 0;
        while (time.round() as usize) < envelope.len() {
            let slot = time.round() as usize;
            envelope[slot] = if index % 2 == 0 { 1.0 } else { 0.35 };
            time += 100.0 * 60.0 / 180.0;
            index += 1;
        }
        let tempo = estimate_tempo(&envelope, 100.0).unwrap();
        assert!((tempo.bpm - 90.0).abs() < 2.0, "got {}", tempo.bpm);
    }

    #[test]
    fn keeps_slow_tempo_with_stronger_eighth_notes() {
        // 97 BPM quarter notes with audible but weaker eighth-note percussion,
        // typical of pop/rock tracks. The autocorrelation comb nearly matches
        // the doubled tempo, but the off-beat accents are clearly softer.
        let mut envelope = vec![0.0f32; 1_500];
        let mut time = 0.0f64;
        let mut index = 0;
        while (time.round() as usize) < envelope.len() {
            let slot = time.round() as usize;
            envelope[slot] = if index % 2 == 0 { 1.0 } else { 0.55 };
            time += 100.0 * 60.0 / (97.0 * 2.0);
            index += 1;
        }
        let tempo = estimate_tempo(&envelope, 100.0).unwrap();
        assert!((tempo.bpm - 97.0).abs() < 2.0, "got {}", tempo.bpm);
    }

    #[test]
    fn tracks_beats_close_to_regular_onsets() {
        let period = 47.0;
        let envelope = pulse_envelope(1_500, period, 1.0);
        let frames = track_beats(&envelope, period);
        assert!(frames.len() > 25, "{}", frames.len());
        for (index, &frame) in frames.iter().enumerate() {
            let expected = index * period as usize;
            assert!(
                (frame as i64 - expected as i64).abs() <= 2,
                "beat {index} at {frame}, expected {expected}"
            );
        }
    }

    #[test]
    fn active_region_ignores_silent_intro_and_outro() {
        let mut levels = vec![0.0001f32; 1_200];
        for level in levels.iter_mut().skip(200).take(800) {
            *level = 0.3;
        }
        let (start, end) = active_region(&levels, 100.0).unwrap();
        assert!((start - 2.0).abs() < 0.4, "start {start}");
        assert!((end - 10.0).abs() < 0.4, "end {end}");
        assert!(active_region(&vec![0.0f32; 500], 100.0).is_none());
    }

    fn write_pcm16_wav(path: &Path, sample_rate: u32, samples: &[f32]) {
        let data: Vec<u8> = samples
            .iter()
            .flat_map(|&sample| ((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
            .collect();
        let mut wave = b"RIFF".to_vec();
        wave.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wave.extend_from_slice(b"WAVEfmt ");
        wave.extend_from_slice(&16u32.to_le_bytes());
        wave.extend_from_slice(&1u16.to_le_bytes());
        wave.extend_from_slice(&1u16.to_le_bytes());
        wave.extend_from_slice(&sample_rate.to_le_bytes());
        wave.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wave.extend_from_slice(&2u16.to_le_bytes());
        wave.extend_from_slice(&16u16.to_le_bytes());
        wave.extend_from_slice(b"data");
        wave.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wave.extend_from_slice(&data);
        std::fs::write(path, wave).unwrap();
    }

    /// Build a simple rhythmic test track: silent lead-in, kick-like clicks with
    /// a sustained pad, and a silent tail.
    fn synthetic_track(
        sample_rate: u32,
        lead_in: f64,
        main_seconds: f64,
        tail: f64,
        bpm: f64,
        accents: impl Fn(usize, f64) -> f32,
    ) -> Vec<f32> {
        let total_seconds = lead_in + main_seconds + tail;
        let total = (total_seconds * f64::from(sample_rate)).round() as usize;
        let mut samples = vec![0.0f32; total];
        let beat_period = 60.0 / bpm;
        let beat_count = (main_seconds / beat_period).floor() as usize;
        // Quiet pad so the main section has continuous energy between clicks.
        for (index, sample) in samples.iter_mut().enumerate() {
            let time = index as f64 / f64::from(sample_rate);
            if time >= lead_in && time < lead_in + main_seconds {
                *sample += 0.06 * (std::f64::consts::TAU * 110.0 * time).sin() as f32;
            }
        }
        for beat in 0..beat_count {
            let start = ((lead_in + beat as f64 * beat_period) * f64::from(sample_rate)).round() as usize;
            let level = accents(beat, beat as f64 / beat_count.max(1) as f64);
            let click_samples = (0.09 * f64::from(sample_rate)) as usize;
            for offset in 0..click_samples {
                if let Some(slot) = samples.get_mut(start + offset) {
                    let t = offset as f32 / sample_rate as f32;
                    let envelope = (-t / 0.018).exp();
                    let click = (std::f32::consts::TAU * 950.0 * t).sin() * 0.5
                        + (std::f32::consts::TAU * 72.0 * t).sin();
                    *slot += click * envelope * 0.55 * level;
                }
            }
        }
        samples
    }

    #[test]
    fn waveform_only_skips_tempo_and_beat_detection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pulse.wav");
        let samples = synthetic_track(22_050, 2.5, 10.0, 3.0, 120.0, |_, _| 1.0);
        write_pcm16_wav(&path, 22_050, &samples);
        let result = read_waveform(&path, 120).unwrap();
        assert!((result.duration - 15.5).abs() < 0.1);
        assert!(result.waveform.iter().any(|bin| bin.rms > 0.));
        assert!(result.beats.is_empty() && result.downbeats.is_empty());
        assert!(result.bpm.is_none() && result.beat_detector.is_none());
        assert!(result.main_start.is_none() && result.main_end.is_none());
    }

    #[test]
    fn analyzes_bpm_and_beats_over_the_main_section_only() {
        let sample_rate = 22_050;
        let samples = synthetic_track(sample_rate, 2.5, 10.0, 3.0, 120.0, |_, _| 1.0);
        let directory = std::env::temp_dir().join(format!("bereal-audio-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("beat.wav");
        write_pcm16_wav(&path, sample_rate, &samples);
        let analysis = analyze_audio(&path, 120);
        std::fs::remove_dir_all(&directory).unwrap();
        let analysis = analysis.unwrap();

        assert!((analysis.duration - 15.5).abs() < 0.1, "duration {}", analysis.duration);
        let bpm = analysis.bpm.expect("tempo");
        assert!((119..=121).contains(&bpm), "bpm {bpm}");
        assert!(analysis.beat_confidence.unwrap_or(0.0) > 0.2);
        let main_start = analysis.main_start.unwrap();
        let main_end = analysis.main_end.unwrap();
        assert!((main_start - 2.5).abs() < 0.8, "main start {main_start}");
        assert!((main_end - 12.5).abs() < 0.8, "main end {main_end}");
        assert!(analysis.beats.len() >= 15, "beats {:?}", analysis.beats);
        // Every detected beat should sit close to the 120 BPM grid inside the main section.
        let offset = analysis.beats[0] - 2.5;
        assert!(offset.abs() < 0.09, "first beat {}", analysis.beats[0]);
        for beat in &analysis.beats {
            let relative = (*beat - analysis.beats[0]) / 0.5;
            assert!((relative - relative.round()).abs() < 0.12, "off-grid beat {beat}");
            assert!(*beat > main_start - 0.2 && *beat < main_end + 0.2);
        }
        assert_eq!(analysis.beat_levels.len(), analysis.beats.len());
    }

    #[test]
    fn estimates_tempo_across_the_whole_track_not_just_the_first_ninety_seconds() {
        let sample_rate = 8_000;
        let samples = synthetic_track(sample_rate, 2.0, 102.0, 2.0, 100.0, |_, _| 1.0);
        let directory = std::env::temp_dir().join(format!("bereal-audio-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("long.wav");
        write_pcm16_wav(&path, sample_rate, &samples);
        let analysis = analyze_audio(&path, 60).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        let bpm = analysis.bpm.expect("tempo");
        assert!((99..=101).contains(&bpm), "bpm {bpm}");
        assert!(analysis.beats.len() > 150, "beats {}", analysis.beats.len());
        assert!(analysis.beats.last().copied().unwrap_or(0.0) > 95.0);
    }

    #[test]
    fn quiet_intro_and_silence_do_not_shift_the_main_tempo() {
        let sample_rate = 22_050;
        let main = synthetic_track(sample_rate, 0.0, 12.0, 0.0, 96.0, |_, _| 1.0);
        let mut samples = vec![0.0f32; (4.0 * sample_rate as f64) as usize];
        // Very quiet, slow intro noise that would confuse a raw-RMS onset detector.
        for (index, sample) in samples.iter_mut().enumerate() {
            let time = index as f64 / f64::from(sample_rate);
            *sample = 0.012 * (std::f64::consts::TAU * 200.0 * time).sin() as f32;
        }
        samples.extend_from_slice(&main);
        samples.extend(std::iter::repeat_n(0.0f32, (2.0 * sample_rate as f64) as usize));
        let directory = std::env::temp_dir().join(format!("bereal-audio-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("intro.wav");
        write_pcm16_wav(&path, sample_rate, &samples);
        let analysis = analyze_audio(&path, 80).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        let bpm = analysis.bpm.expect("tempo");
        assert!((95..=97).contains(&bpm), "bpm {bpm}");
        let first = analysis.beats.first().copied().unwrap_or(0.0);
        assert!(first > 3.5, "first beat {first} should be in the main section");
    }

    #[test]
    fn keeps_signed_peaks_and_energy_after_long_waveform_compaction() {
        let mut waveform = Waveform::default();
        let mut quiet = SampleWindow::default();
        quiet.add(-0.05);
        quiet.add(0.1);
        for _ in 0..66_000 {
            waveform.push(quiet);
        }
        let mut accent = SampleWindow::default();
        accent.add(-0.8);
        accent.add(1.0);
        waveform.push(accent);

        let bins = waveform.finish(100);
        assert_eq!(bins.len(), 100);
        assert_eq!((bins[0].min, bins[0].max), (-0.05, 0.1));
        assert_eq!((bins[99].min, bins[99].max), (-0.8, 1.0));
        assert!((bins[0].rms - 0.07906).abs() < 1e-5);
        assert!(bins[99].rms > bins[0].rms);
        assert!(bins[99].rms < 0.1);
    }

    #[test]
    fn distinguishes_quiet_and_sustained_audio_with_the_same_peak() {
        let mut sparse = SampleWindow::default();
        let mut sustained = SampleWindow::default();
        for i in 0..100 {
            let sample = if i % 2 == 0 { 1.0 } else { -1.0 };
            sparse.add(if i < 2 { sample } else { 0.0 });
            sustained.add(sample);
        }
        let mut waveform = Waveform::default();
        waveform.push(sparse);
        waveform.push(sustained);
        let bins = waveform.finish(100);
        assert_eq!((bins[0].min, bins[0].max), (bins[1].min, bins[1].max));
        assert!((bins[0].rms - 0.14142).abs() < 1e-5);
        assert_eq!(bins[1].rms, 1.0);
    }
}
