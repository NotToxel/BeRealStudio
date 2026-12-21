use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveformBin {
    pub min: f32,
    pub max: f32,
    pub rms: f32,
}

/// Decode the track into signed peaks and RMS levels on a fixed full-scale axis.
pub fn analyze_audio(path: &Path, buckets: usize) -> Result<AudioAnalysis> {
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
    let mut tempo_levels = Vec::with_capacity(TEMPO_BLOCK_LIMIT);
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
                for frame in samples.samples().chunks_exact(channel_count) {
                    for &sample in frame {
                        block.add(sample);
                    }
                    block_position += 1;
                    if block_position == block_frames {
                        if tempo_levels.len() < TEMPO_BLOCK_LIMIT {
                            tempo_levels.push(block.rms());
                        }
                        waveform.push(std::mem::take(&mut block));
                        block_position = 0;
                    }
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
        waveform.push(block);
    }
    let waveform = waveform.finish(bucket_count);
    let bpm = estimate_tempo(&tempo_levels, sample_rate as f64 / block_frames as f64);

    Ok(AudioAnalysis {
        title,
        duration,
        sample_rate,
        channels,
        waveform,
        bpm,
    })
}

// 90 seconds of 10 ms energy measurements is enough for an approximate tempo.
const TEMPO_BLOCK_LIMIT: usize = 9_000;

fn estimate_tempo(levels: &[f32], blocks_per_second: f64) -> Option<u16> {
    if (levels.len() as f64) < 8.0 * blocks_per_second {
        return None;
    }
    let onsets: Vec<_> = levels
        .windows(3)
        .map(|window| (window[2] - window[0]).max(0.0))
        .collect();
    let shortest = (blocks_per_second * 60.0 / 190.0).round() as usize;
    let longest = (blocks_per_second * 60.0 / 60.0).round() as usize;
    let correlations: Vec<f32> = (shortest..=longest)
        .map(|lag| {
            let (dot, energy_a, energy_b) = onsets.iter().zip(&onsets[lag..]).fold(
                (0.0, 0.0, 0.0),
                |(dot, energy_a, energy_b), (a, b)| {
                    (dot + a * b, energy_a + a * a, energy_b + b * b)
                },
            );
            dot / (energy_a * energy_b).sqrt().max(1e-6)
        })
        .collect();
    let best = correlations.iter().copied().fold(0.0_f32, f32::max);
    if best < 0.2 {
        return None;
    }
    // Prefer a strong early peak over a multiple of the same beat period.
    let index = correlations.iter().enumerate().position(|(i, &score)| {
        score >= best * 0.92
            && i.checked_sub(1)
                .is_none_or(|previous| score >= correlations[previous])
            && correlations.get(i + 1).is_none_or(|next| score >= *next)
    })?;
    Some((60.0 * blocks_per_second / (shortest + index) as f64).round() as u16)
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

    #[test]
    fn estimates_tempo_from_a_regular_pulse_and_rejects_silence() {
        let mut levels = vec![0.0; 1_000];
        assert_eq!(estimate_tempo(&levels, 100.0), None);
        for beat in levels.iter_mut().step_by(50) {
            *beat = 1.0;
        }
        assert_eq!(estimate_tempo(&levels, 100.0), Some(120));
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
