use super::audio::{self, AudioAnalysis};
use anyhow::Result;
use beat_this::{BeatThis, Model, RtenRuntime, Runtime, Tensor};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

pub static MODELS: OnceLock<PathBuf> = OnceLock::new();

#[derive(PartialEq)]
struct Key(PathBuf, u64, SystemTime);

fn key(path: &Path) -> Result<Key> {
    let meta = path.metadata()?;
    Ok(Key(path.canonicalize()?, meta.len(), meta.modified()?))
}

// Serialize model runs so preview and export can share in-flight work and memory.
// Only compact analysis results survive the run, never decoded audio.
static CACHE: Mutex<Vec<(Key, AudioAnalysis)>> = Mutex::new(Vec::new());

pub fn analyze(path: &Path) -> Result<AudioAnalysis> {
    analyze_with_progress(path, &|_| {})
}

pub fn analyze_with_progress(path: &Path, progress: &dyn Fn(u8)) -> Result<AudioAnalysis> {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let id = key(path)?;
    if let Some(i) = cache.iter().position(|(k, _)| k == &id) {
        let entry = cache.remove(i);
        let result = entry.1.clone();
        cache.push(entry);
        return Ok(result);
    }
    let analysis = MODELS
        .get()
        .and_then(|dir| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| detect(path, dir, progress)))
                .ok()?
                .ok()
        })
        .map(Ok)
        .unwrap_or_else(|| audio::analyze_audio(path, 500))?;
    if key(path)? == id {
        cache.retain(|(k, _)| k.0 != id.0);
        if cache.len() >= 6 {
            cache.remove(0);
        }
        cache.push((id, analysis.clone()));
    }
    Ok(analysis)
}

// The stream buffers the mel features until finish(). Count completed model
// windows here so the expensive part of analysis also advances the UI.
struct MeteredModel<'a> {
    model: <RtenRuntime as Runtime>::Model,
    after_run: &'a dyn Fn(),
}

impl Model for MeteredModel<'_> {
    fn run(
        &mut self,
        inputs: &[(&str, &Tensor)],
    ) -> Result<std::collections::HashMap<String, Tensor>> {
        let output = self.model.run(inputs)?;
        (self.after_run)();
        Ok(output)
    }
}

fn detect(path: &Path, dir: &Path, progress: &dyn Fn(u8)) -> Result<AudioAnalysis> {
    use std::cell::Cell;
    progress(1);
    let windows = Cell::new(1usize);
    let finished = Cell::new(0usize);
    let report = || {
        finished.set(finished.get() + 1);
        progress((20 + 79 * finished.get() / windows.get()).min(99) as u8);
    };
    let mut model = BeatThis::from_models(
        MeteredModel {
            model: RtenRuntime.load_model(&dir.join("mel_spectrogram.onnx"))?,
            after_run: &|| {},
        },
        MeteredModel {
            model: RtenRuntime.load_model(&dir.join("beat_this_small.onnx"))?,
            after_run: &report,
        },
    );
    let mut decoded = 0u64;
    let mut last = 1;
    let mut init = Some(&mut model);
    let mut stream = None;
    let (mut analysis, levels, rate) =
        audio::decode_audio(path, 500, true, |sample_rate, mono, length| {
            decoded += mono.len() as u64;
            if let Some(total) = length.filter(|n| *n > 0) {
                let percent = 1 + (18 * decoded / total).min(18) as u8;
                if percent > last {
                    progress(percent);
                    last = percent;
                }
            }
            if let Some(model) = init.take() {
                stream = model.stream(sample_rate).ok();
            }
            if stream.as_mut().is_some_and(|s| s.push(mono).is_err()) {
                stream = None;
            }
        })?;
    let (Some(start), Some(end), Some(stream)) = (analysis.main_start, analysis.main_end, stream)
    else {
        return Ok(analysis);
    };
    // beat-this 1.1 uses 50 mel frames/s and a 1500-frame window with 6 frames of overlap per side.
    windows.set(((analysis.duration * 50.) as usize + 1).div_ceil(1488));
    progress(20);
    let Ok(result) = stream.finish() else {
        return Ok(analysis);
    };
    let beats: Vec<_> = result
        .beats
        .into_iter()
        .map(f64::from)
        .filter(|t| *t >= start && *t <= end && *t < analysis.duration)
        .collect();
    let Some(bpm) = steady_tempo(&beats) else {
        return Ok(analysis);
    };
    analysis.downbeats = result
        .downbeats
        .into_iter()
        .map(f64::from)
        .filter(|t| *t >= start && *t <= end && t.is_finite())
        .collect();
    analysis.beat_levels = audio::beat_energy_levels(&beats, &levels, rate);
    analysis.beats = beats;
    analysis.bpm = Some(bpm);
    analysis.beat_confidence = None;
    analysis.beat_detector = Some("Beat This! Small".into());
    Ok(analysis)
}

fn steady_tempo(beats: &[f64]) -> Option<u16> {
    if beats.len() < 4 {
        return None;
    }
    let mut gaps: Vec<_> = beats.windows(2).map(|p| p[1] - p[0]).collect();
    if gaps.iter().any(|g| !g.is_finite() || *g <= 0.) {
        return None;
    }
    gaps.sort_by(f64::total_cmp);
    let period = (gaps[gaps.len() / 2] + gaps[(gaps.len() - 1) / 2]) / 2.;
    let regular = gaps
        .iter()
        .filter(|g| (**g - period).abs() <= period * 0.25)
        .count();
    if !(0.28..=1.5).contains(&period) || regular * 3 < gaps.len() * 2 {
        return None;
    }
    // Average regular intervals to smooth the model's 20 ms timestamp quantization.
    let sum: f64 = gaps
        .iter()
        .filter(|g| (**g - period).abs() <= period * 0.25)
        .sum();
    Some((60. * regular as f64 / sum).round() as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_limits_preserve_holds_and_every_photo() {
        let limits = Limits {
            fps: 24,
            min: 0.3,
            max: 0.6,
        };
        let plan = preview(None, 10., 12, 2., 3., limits);
        assert_eq!(plan.durations.len(), 12);
        assert_eq!(plan.durations[0], 2.);
        assert_eq!(plan.durations[11], 3.);
        assert!(plan.durations[1..11]
            .iter()
            .all(|d| (0.3..=0.6).contains(d)));
        for n in [4, 25] {
            assert!(preview(None, 10., n, 2., 3., limits).conflict.is_some());
        }
    }

    #[test]
    fn dense_photos_use_real_half_beats_and_flexible_cuts() {
        let audio = AudioAnalysis {
            beats: (0..=20).map(|i| i as f64 / 2.).collect(),
            main_start: Some(0.),
            main_end: Some(10.),
            duration: 10.,
            title: None,
            sample_rate: 44100,
            channels: 2,
            waveform: vec![],
            beat_confidence: None,
            beat_detector: None,
            bpm: Some(120),
            downbeats: vec![],
            beat_levels: vec![],
        };
        let limits = Limits {
            fps: 24,
            min: 0.,
            max: 0.,
        };
        for n in [12, 28, 60] {
            let plan = preview(Some(&audio), 10., n, 1., 1., limits);
            assert_eq!(plan.durations.len(), n);
            assert_eq!(plan.durations[0], 1.);
            assert_eq!(plan.durations[n - 1], 1.);
            assert!(plan.durations.iter().all(|d| *d >= 1. / 24.));
            assert!((plan.durations.iter().sum::<f64>() - 10.).abs() < 1e-6);
            assert!(plan.whole_cuts > 0);
            if n > 20 {
                assert!(plan.half_cuts > 0);
            }
        }
    }

    #[test]
    fn reject_unreliable_grids() {
        assert_eq!(steady_tempo(&[0., 0.5, 1., 1.5]), Some(120));
        assert_eq!(steady_tempo(&[0., 0.2, 0.4, 0.6]), None);
        assert_eq!(steady_tempo(&[0., 0.3, 1., 2.5]), None);
        assert_eq!(steady_tempo(&[]), None);
    }
}

use super::timing::{self, BeatGrid};

pub fn grid(analysis: &AudioAnalysis) -> Option<BeatGrid<'_>> {
    Some(BeatGrid {
        beats: &analysis.beats,
        levels: &analysis.beat_levels,
        downbeats: &analysis.downbeats,
        main_start: analysis.main_start?,
        main_end: analysis.main_end?,
    })
}

#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub fps: u32,
    pub min: f64,
    pub max: f64,
}

#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub durations: Vec<f64>,
    capacity: usize,
    half_capacity: usize,
    pub fallback_reason: Option<String>,
    pub conflict: Option<String>,
    pub whole_cuts: usize,
    pub half_cuts: usize,
}

// Preview and export share integer frame boundaries. Reserve explicit bookends,
// then leave enough frames for every remaining photo before snapping each cut.
pub fn preview(
    analysis: Option<&AudioAnalysis>,
    total: f64,
    count: usize,
    start: f64,
    end: f64,
    limits: Limits,
) -> Preview {
    let mut plan = Preview::default();
    let fps = limits.fps.max(1) as f64;
    let frame = |time: f64| (time * fps).round() as i64;
    let frames = frame(total);
    let first = frame(start.max(0.));
    let last = frame(end.max(0.));
    let min = ((limits.min.clamp(0., 7200.) * fps - 1e-8).ceil() as i64).max(1);
    let max = if limits.max > 0. {
        (limits.max.min(7200.) * fps + 1e-8).floor() as i64
    } else {
        frames
    };
    let grid = analysis.and_then(grid);
    let mut slots = grid
        .as_ref()
        .map_or_else(Vec::new, |g| timing::usable_beats(total, 0., 0., g));
    let mut halves = Vec::new();
    for pair in slots.windows(2) {
        let [(a, level), (b, next)] = [pair[0], pair[1]];
        halves.push(((a + b) / 2., (level + next) / 2.));
    }
    let inside = |&(t, _): &(f64, f32)| frame(t) > first && frame(t) < frames - last;
    let whole: Vec<_> = slots.iter().map(|b| frame(b.0)).collect();
    let half: Vec<_> = halves.iter().map(|b| frame(b.0)).collect();
    slots.retain(inside);
    halves.retain(inside);
    let held = usize::from(first > 0) + usize::from(last > 0);
    if !slots.is_empty() {
        plan.capacity = slots.len() + 1 + held;
        plan.half_capacity = plan.capacity + halves.len();
    }
    if count == 0 {
        return plan;
    }
    let conflict = |plan: &mut Preview, message: &str| {
        plan.conflict = Some(message.into());
    };
    if count == 1 {
        if frames < min || frames > max || frames < first + last {
            conflict(
                &mut plan,
                "One photo fills the entire video. Adjust its length limits or the holds.",
            );
        } else {
            plan.durations.push(frames as f64 / fps);
        }
        return plan;
    }
    let active = frames - first - last;
    let n = count - held;
    if active < n as i64 || (n == 0 && active != 0) {
        conflict(
            &mut plan,
            "The holds and photo count don’t fit. Adjust the holds, video length or photo count.",
        );
        return plan;
    }
    if n > 0 && (min > max || active < min * n as i64 || active > max * n as i64) {
        conflict(&mut plan, &format!("These photos need an average of {:.3} s outside the holds. Adjust photo limits, video length or photo count.", active as f64 / fps / n as f64));
        return plan;
    }
    if first > 0 {
        plan.durations.push(first as f64 / fps);
    }
    if n > slots.len() + 1 {
        slots.extend(halves);
        slots.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let cuts = if n > 1 && n <= slots.len() + 1 {
        timing::beat_slots(&slots, n, grid.as_ref().map_or(&[], |g| g.downbeats)).ok()
    } else {
        None
    };
    if n > 1 && slots.is_empty() {
        plan.fallback_reason =
            Some("No usable beats here. Photos are spaced evenly between holds.".into());
    }
    let mut previous = first;
    for i in 1..=n {
        let remaining = (n - i) as i64;
        let low = (previous + min).max(frames - last - remaining * max);
        let high = (previous + max).min(frames - last - remaining * min);
        let ideal = first + (active as f64 * i as f64 / n as f64).round() as i64;
        let target = cuts
            .as_ref()
            .and_then(|v| v.get(i - 1))
            .map_or(ideal, |&t| frame(t));
        let mut cut = target.clamp(low, high);
        if i < n {
            // Avoid snapping long stretches of silence or creating tiny slivers
            // when even half beats are too sparse for this many photos.
            let tolerance = (active / n as i64 / 3).max(1);
            let nearest = |points: &[i64]| {
                let pos = points.partition_point(|&t| t < cut);
                points[pos.saturating_sub(1)..(pos + 1).min(points.len())]
                    .iter()
                    .copied()
                    .filter(|&t| t >= low && t <= high && (t - cut).abs() <= tolerance)
                    .min_by_key(|&t| (t - cut).abs())
            };
            if whole.binary_search(&cut).is_err() && half.binary_search(&cut).is_err() {
                cut = nearest(&whole).or_else(|| nearest(&half)).unwrap_or(cut);
            }
        }
        plan.durations.push((cut - previous) as f64 / fps);
        previous = cut;
    }
    if last > 0 {
        plan.durations.push(last as f64 / fps);
    }
    let mut boundary = 0;
    for &duration in plan.durations.iter().take(count - 1) {
        boundary += frame(duration);
        if whole.binary_search(&boundary).is_ok() {
            plan.whole_cuts += 1;
        } else if half.binary_search(&boundary).is_ok() {
            plan.half_cuts += 1;
        }
    }
    plan
}

// Weight elapsed time sublinearly. This discourages selecting adjacent bursts
// without letting a single long holiday gap consume most of the selection.
pub fn spread_indices(times: &[Option<i64>], limit: usize) -> Vec<usize> {
    if limit >= times.len() {
        return (0..times.len()).collect();
    }
    if limit < 2 {
        return (0..limit).collect();
    }
    let mut mass = vec![0.0];
    for pair in times.windows(2) {
        let weight = match pair {
            [Some(a), Some(b)] => (b.saturating_sub(*a).clamp(60, 86400) as f64).sqrt(),
            _ => 86400_f64.sqrt(),
        };
        mass.push(mass.last().unwrap() + weight);
    }
    let mut selected = vec![0];
    for i in 1..limit - 1 {
        let target = mass.last().unwrap() * i as f64 / (limit - 1) as f64;
        let right = mass.partition_point(|&x| x < target);
        let nearest = if target - mass[right - 1] < mass[right] - target {
            right - 1
        } else {
            right
        };
        selected.push(nearest.clamp(selected[i - 1] + 1, times.len() - limit + i));
    }
    selected.push(times.len() - 1);
    selected
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    #[test]
    fn preserves_endpoints_and_avoids_bursts() {
        let times = [Some(0), Some(1), Some(2), Some(86400), Some(172800)];
        assert_eq!(spread_indices(&times, 3), vec![0, 3, 4]);
        assert_eq!(spread_indices(&[None; 7], 4), vec![0, 2, 4, 6]);
        for n in 2..=times.len() {
            let chosen = spread_indices(&times, n);
            assert_eq!(chosen.len(), n);
            assert!(chosen.windows(2).all(|w| w[0] < w[1]));
        }
    }
}
