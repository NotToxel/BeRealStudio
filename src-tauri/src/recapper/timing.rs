use crate::pipeline::types::SpeedMode;
use std::cmp::Ordering;

/// Beat grid extracted from the soundtrack's main musical section.
pub struct BeatGrid<'a> {
    /// Detected beat timestamps in seconds, sorted ascending.
    pub beats: &'a [f64],
    /// Smoothed loudness of each beat interval, normalised to 0..1.
    pub downbeats: &'a [f64],
    pub levels: &'a [f32],
    /// Start of the main section (quiet intros before this are ignored).
    pub main_start: f64,
    /// End of the main section (quiet outros after this are ignored).
    pub main_end: f64,
}

/// Result of pacing calculation, including details used for log messages.
#[derive(Debug, Clone, Default)]
pub struct PacingPlan {
    pub durations: Vec<f64>,
    /// Some(1) for whole-beat synchronization, None for other modes or fallback.
    pub beat_subdivision: Option<u32>,
    pub fallback_reason: Option<String>,
}

/// Loudness only nudges pacing: a gentle gain keeps calmer and louder sections
/// balanced instead of producing bursts of very short clips.
const BEAT_ENERGY_GAIN: f64 = 0.35;

/// Keep neighbouring photo durations close to the average beat span.
const BEAT_MIN_GAP_RATIO: f64 = 0.85;
const BEAT_MAX_GAP_RATIO: f64 = 1.30;

/// Calculate per-image display durations for the Recapper slideshow.
///
/// - `total_duration`: audio duration in seconds
/// - `count`: number of images
/// - `start_padding`: extra time for first image
/// - `end_padding`: extra time for last image
/// - `speed_mode`: Ramp, Even, Accelerate, Decelerate, Wave or Beat
/// - `beats`: optional beat grid, required for `SpeedMode::Beat`
pub fn calculate_durations(
    total_duration: f64,
    count: usize,
    start_padding: f64,
    end_padding: f64,
    speed_mode: &SpeedMode,
    beats: Option<&BeatGrid>,
) -> Vec<f64> {
    plan_pacing(
        total_duration,
        count,
        start_padding,
        end_padding,
        speed_mode,
        beats,
    )
    .durations
}

pub fn plan_pacing(
    total_duration: f64,
    count: usize,
    start_padding: f64,
    end_padding: f64,
    speed_mode: &SpeedMode,
    beats: Option<&BeatGrid>,
) -> PacingPlan {
    if count == 0 || !total_duration.is_finite() || total_duration <= 0.0 {
        return PacingPlan::default();
    }
    if count == 1 {
        return PacingPlan {
            durations: vec![total_duration],
            ..Default::default()
        };
    }

    // Sanitize paddings: cannot exceed 80% of total_duration combined to prevent desync
    let max_combined_padding = total_duration * 0.8;
    let raw_start = start_padding.max(0.0);
    let raw_end = end_padding.max(0.0);
    let (clean_start_pad, clean_end_pad) = if raw_start + raw_end > max_combined_padding {
        let ratio = max_combined_padding / (raw_start + raw_end).max(0.001);
        (raw_start * ratio, raw_end * ratio)
    } else {
        (raw_start, raw_end)
    };
    let active = (total_duration - clean_start_pad - clean_end_pad).max(0.001);

    if matches!(speed_mode, SpeedMode::Beat) {
        let beat_result = match beats {
            Some(grid) => beat_durations(
                total_duration,
                count,
                clean_start_pad,
                clean_end_pad,
                grid,
            ),
            None => Err(
                "No steady beat was detected in the soundtrack; using Even pace instead of beat sync."
                    .to_string(),
            ),
        };
        return match beat_result {
            Ok((durations, subdivision)) => PacingPlan {
                durations,
                beat_subdivision: Some(subdivision),
                fallback_reason: None,
            },
            Err(reason) => PacingPlan {
                durations: weighted_durations(
                    active,
                    count,
                    &SpeedMode::Even,
                    clean_start_pad,
                    clean_end_pad,
                ),
                beat_subdivision: None,
                fallback_reason: Some(reason),
            },
        };
    }

    PacingPlan {
        durations: weighted_durations(
            active,
            count,
            speed_mode,
            clean_start_pad,
            clean_end_pad,
        ),
        ..Default::default()
    }
}

fn weighted_durations(
    active: f64,
    count: usize,
    speed_mode: &SpeedMode,
    clean_start_pad: f64,
    clean_end_pad: f64,
) -> Vec<f64> {
    let mut durations: Vec<f64> = match speed_mode {
        SpeedMode::Ramp => {
            // Quadratic ramp: w = 1 + 2x² where x ∈ [-1, 1] (slow start & end, fast middle)
            let weights: Vec<f64> = (0..count)
                .map(|i| {
                    let x = -1.0 + 2.0 * i as f64 / (count - 1) as f64;
                    1.0 + 2.0 * x * x
                })
                .collect();
            let weight_sum: f64 = weights.iter().sum::<f64>().max(0.0001);
            weights.iter().map(|w| w / weight_sum * active).collect()
        }
        SpeedMode::Even | SpeedMode::Beat => vec![active / count as f64; count],
        SpeedMode::Accelerate => {
            // Accelerate: starts slow and speeds up towards the finale
            let weights: Vec<f64> = (0..count)
                .map(|i| {
                    let t = i as f64 / (count - 1) as f64;
                    1.0 + 2.5 * (1.0 - t) * (1.0 - t)
                })
                .collect();
            let weight_sum: f64 = weights.iter().sum::<f64>().max(0.0001);
            weights.iter().map(|w| w / weight_sum * active).collect()
        }
        SpeedMode::Decelerate => {
            // Decelerate: starts fast with high energy and slows down for an emotional finale
            let weights: Vec<f64> = (0..count)
                .map(|i| {
                    let t = i as f64 / (count - 1) as f64;
                    1.0 + 2.5 * t * t
                })
                .collect();
            let weight_sum: f64 = weights.iter().sum::<f64>().max(0.0001);
            weights.iter().map(|w| w / weight_sum * active).collect()
        }
        SpeedMode::Wave => {
            // Wave: oscillating speed rhythm
            let weights: Vec<f64> = (0..count)
                .map(|i| {
                    let t = i as f64 / (count - 1) as f64;
                    1.0 + (std::f64::consts::PI * 3.0 * t).sin().abs()
                })
                .collect();
            let weight_sum: f64 = weights.iter().sum::<f64>().max(0.0001);
            weights.iter().map(|w| w / weight_sum * active).collect()
        }
    };

    // Apply padding to first and last
    if let Some(first) = durations.first_mut() {
        *first += clean_start_pad;
    }
    if let Some(last) = durations.last_mut() {
        *last += clean_end_pad;
    }

    durations
}

/// Skip isolated extra onsets and leave room for both edge photos.
pub fn usable_beats(total: f64, start_pad: f64, end_pad: f64, grid: &BeatGrid) -> Vec<(f64, f32)> {
    let scale = (total * 0.8 / (start_pad + end_pad).max(0.001)).min(1.);
    let start_pad = start_pad * scale;
    let end_pad = end_pad * scale;
    let mut gaps: Vec<_> = grid.beats.windows(2).map(|w| w[1]-w[0])
        .filter(|d| d.is_finite() && *d > 0.).collect();
    gaps.sort_by(f64::total_cmp);
    let period = gaps.get(gaps.len()/2).copied().unwrap_or(0.5).clamp(0.28, 1.5);
    let edge = period * 0.55;
    let main_start = grid.main_start.clamp(0.0, total);
    let main_end = grid.main_end.clamp(main_start, total);
    let min_first_cut = start_pad.max(main_start).clamp(0.0, total);
    let max_last_cut = (total - end_pad).min(main_end).clamp(0.0, total);

    let has_levels = grid.levels.len() == grid.beats.len();
    let mut beats: Vec<(f64, f32)> = grid
        .beats
        .iter()
        .enumerate()
        .filter_map(|(index, &beat)| {
            if !beat.is_finite() || beat < edge || total - beat < edge
                || beat + 1e-9 < min_first_cut
                || beat > max_last_cut + 1e-9
                || beat >= total - 1e-4
            {
                return None;
            }
            let level = if has_levels && grid.levels[index].is_finite() {
                grid.levels[index].clamp(0.0, 1.0)
            } else {
                0.5
            };
            Some((beat.clamp(0.0, total), level))
        })
        .collect();
    beats.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    let mut last = f64::NEG_INFINITY;
    beats.retain(|&(t, _)| {
        if t - last < 0.7 * period { return false; }
        last = t;
        true
    });
    beats
}

fn beat_durations(
    total: f64, count: usize, start_pad: f64, end_pad: f64, grid: &BeatGrid,
) -> Result<(Vec<f64>, u32), String> {
    let beats = usable_beats(total, start_pad, end_pad, grid);
    if beats.is_empty() {
        return Err("No usable beats in this section. Using Even pace.".into());
    }
    if count - 1 > beats.len() {
        return Err(format!("{} photos fit on whole beats. Using Even pace to keep all {count} photos.", beats.len()+1));
    }
    let cuts = beat_slots(&beats, count, grid.downbeats)?;
    let mut durations = Vec::with_capacity(count);
    let mut cursor = 0.0;
    for cut in cuts {
        let duration = cut - cursor;
        if !duration.is_finite() || duration <= 0.0 {
            return Err(
                "Beat-synced cut placement produced an invalid timing; using Even pace instead of beat sync."
                    .to_string(),
            );
        }
        durations.push(duration);
        cursor = cut;
    }
    let tail = total - cursor;
    if !tail.is_finite() || tail <= 0.0 {
        return Err(
            "Beat-synced cut placement left no room for the final photo; using Even pace instead of beat sync."
                .to_string(),
        );
    }
    durations.push(tail);
    Ok((durations, 1))
}

pub(super) fn beat_slots(beats: &[(f64, f32)], count: usize, downbeats: &[f64]) -> Result<Vec<f64>, String> {
    let grid_times: Vec<_> = beats.iter().map(|b| b.0).collect();
    let mut levels: Vec<_> = beats.iter().map(|b| f64::from(b.1)).collect();
    // A downbeat anchors each bar. Group four bars as a phrase estimate.
    // With no meter information use fixed sixteen-beat windows.
    let mut accents = vec![false; beats.len()];
    let mut boundaries = vec![0];
    if downbeats.is_empty() {
        boundaries.extend((16..beats.len()).step_by(16));
    } else {
        for (bar, &time) in downbeats.iter().enumerate() {
            let i = grid_times.partition_point(|t| *t < time - 0.07);
            if i < beats.len() && (grid_times[i] - time).abs() <= 0.07 {
                accents[i] = true;
                if bar % 4 == 0 && i > *boundaries.last().unwrap() { boundaries.push(i); }
            }
        }
    }
    boundaries.push(beats.len());
    for pair in boundaries.windows(2) {
        let phrase = &mut levels[pair[0]..pair[1]];
        let mean = phrase.iter().sum::<f64>() / phrase.len() as f64;
        phrase.fill(mean);
    }
    let targets = beat_cut_targets(&grid_times, &levels, count);
    let total_slots = grid_times.len()-1;
    let cut_count = targets.len();
    let average_gap = total_slots as f64 / count as f64;
    let max_feasible_minimum = if cut_count > 1 {
        total_slots / (cut_count - 1)
    } else {
        total_slots
    };
    let minimum_gap = ((average_gap * BEAT_MIN_GAP_RATIO).floor() as usize)
        .clamp(1, max_feasible_minimum.max(1));
    let maximum_gap = ((average_gap * BEAT_MAX_GAP_RATIO).ceil() as usize).max(minimum_gap);
    let mut cuts = Vec::with_capacity(cut_count);
    let mut previous_index: Option<usize> = None;
    for (index, &target) in targets.iter().enumerate() {
        let remaining_after = cut_count - 1 - index;
        let mut lowest = previous_index.map_or(0, |previous| previous.saturating_add(minimum_gap));
        let mut highest = total_slots.saturating_sub(remaining_after.saturating_mul(minimum_gap));
        if let Some(previous) = previous_index {
            highest = highest.min(previous.saturating_add(maximum_gap));
        }
        if lowest > highest {
            // Relax the balance bounds only if they cannot fit the remaining cuts.
            lowest = previous_index.map_or(0, |previous| previous.saturating_add(1));
            highest = total_slots.saturating_sub(remaining_after);
            if let Some(previous) = previous_index {
                highest = highest.min(previous.saturating_add(maximum_gap.max(1)));
            }
        }
        if lowest > highest {
            return Err(
                "Could not fit every photo between the detected beats; using Even pace instead of beat sync."
                    .to_string(),
            );
        }
        let nearest = ((target + 1e-9).round() as usize).clamp(lowest, highest);
        // Prefer a nearby bar start only when it preserves the local cadence.
        let chosen = (nearest.saturating_sub(1).max(lowest)..=(nearest+1).min(highest))
            .find(|&i| accents[i] && (i as f64 - target).abs() <= 0.72
                && (average_gap >= 2.0 || i == nearest))
            .unwrap_or(nearest);
        cuts.push(grid_times[chosen]);
        previous_index = Some(chosen);
    }

    Ok(cuts)
}

/// Target cut positions for beat mode, expressed as fractional grid-slot
/// indices. With uniform loudness these are evenly spaced across the beat
/// window. With varying loudness they are quantiles of the gently weighted,
/// smoothed loudness integral, so louder parts receive slightly more cuts
/// without turning into bursts.
fn beat_cut_targets(
    beat_times: &[f64],
    levels: &[f64],
    count: usize,
) -> Vec<f64> {
    let cuts_needed = count - 1;
    if beat_times.is_empty() || cuts_needed == 0 {
        return Vec::new();
    }
    if beat_times.len() == 1 {
        return vec![0.0; cuts_needed];
    }

    let mut cumulative = Vec::with_capacity(beat_times.len());
    cumulative.push(0.0);
    for index in 0..beat_times.len() - 1 {
        let density = 1.0 + BEAT_ENERGY_GAIN * 0.5 * (levels[index] + levels[index + 1]);
        cumulative.push(
            cumulative[index] + density * (beat_times[index + 1] - beat_times[index]),
        );
    }
    let total_slots = (beat_times.len() - 1) as f64;
    let total_mass = *cumulative.last().unwrap_or(&0.0);
    if !(total_mass > 0.0) {
        return (1..count)
            .map(|index| total_slots * index as f64 / count as f64)
            .collect();
    }

    let last_interval = beat_times.len() - 2;
    (1..count)
        .map(|index| {
            let target_mass = total_mass * index as f64 / count as f64;
            let interval = match cumulative.binary_search_by(|value| {
                value.partial_cmp(&target_mass).unwrap_or(Ordering::Less)
            }) {
                Ok(found) => found.min(last_interval),
                Err(insert) => insert.saturating_sub(1).min(last_interval),
            };
            let mass = cumulative[interval + 1] - cumulative[interval];
            let fraction = if mass > 1e-12 {
                ((target_mass - cumulative[interval]) / mass).clamp(0.0, 1.0)
            } else {
                0.0
            };
            interval as f64 + fraction
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear_beats(bpm: f64, start: f64, end: f64) -> Vec<f64> {
        let period = 60.0 / bpm;
        let mut beats = Vec::new();
        let mut time = start;
        while time <= end + 1e-9 {
            beats.push(time);
            time += period;
        }
        beats
    }

    fn cuts_of(durations: &[f64]) -> Vec<f64> {
        let mut cuts = Vec::new();
        let mut time = 0.0;
        for duration in &durations[..durations.len().saturating_sub(1)] {
            time += duration;
            cuts.push(time);
        }
        cuts
    }

    fn assert_on_grid(durations: &[f64], beats: &[f64], subdivision: u32, main: (f64, f64), pads: (f64, f64)) {
        let allowed: Vec<f64> = beats
            .iter()
            .copied()
            .filter(|&beat| beat >= pads.0.max(main.0) - 1e-9 && beat <= pads.1.max(main.0).min(main.1) + 1e-9)
            .collect();
        // Rebuild the allowed beat list the same way the planner does.
        let first = pads.0.max(main.0);
        let last = (durations.iter().sum::<f64>() - pads.1).min(main.1);
        let selected: Vec<f64> = beats
            .iter()
            .copied()
            .filter(|&beat| beat + 1e-9 >= first && beat <= last + 1e-9)
            .collect();
        assert!(!selected.is_empty(), "test setup has no allowed beats: {allowed:?}");
        let mut grid = Vec::new();
        for window in selected.windows(2) {
            for step in 0..subdivision {
                grid.push(window[0] + (window[1] - window[0]) * step as f64 / f64::from(subdivision));
            }
        }
        grid.push(*selected.last().unwrap());
        for cut in cuts_of(durations) {
            assert!(
                grid.iter().any(|grid_time| (grid_time - cut).abs() < 1e-6),
                "cut {cut} is not on the beat grid"
            );
        }
    }

    #[test]
    fn test_even_sums_to_total() {
        let durations = calculate_durations(60.0, 10, 2.0, 3.0, &SpeedMode::Even, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 60.0).abs() < 0.001, "sum={}", sum);
    }

    #[test]
    fn test_ramp_sums_to_total() {
        let durations = calculate_durations(120.0, 20, 2.0, 3.0, &SpeedMode::Ramp, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 120.0).abs() < 0.001, "sum={}", sum);
    }

    #[test]
    fn test_accelerate_sums_to_total() {
        let durations = calculate_durations(60.0, 10, 1.0, 1.0, &SpeedMode::Accelerate, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 60.0).abs() < 0.001, "sum={}", sum);
        assert!(durations[0] > durations[8]);
    }

    #[test]
    fn test_decelerate_sums_to_total() {
        let durations = calculate_durations(60.0, 10, 1.0, 1.0, &SpeedMode::Decelerate, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 60.0).abs() < 0.001, "sum={}", sum);
        assert!(durations[8] > durations[1]);
    }

    #[test]
    fn test_wave_sums_to_total() {
        let durations = calculate_durations(60.0, 10, 1.0, 1.0, &SpeedMode::Wave, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 60.0).abs() < 0.001, "sum={}", sum);
    }

    #[test]
    fn test_boundary_zero_and_negative_inputs() {
        assert!(calculate_durations(0.0, 10, 1.0, 1.0, &SpeedMode::Even, None).is_empty());
        assert!(calculate_durations(-50.0, 10, 1.0, 1.0, &SpeedMode::Even, None).is_empty());
        assert!(calculate_durations(60.0, 0, 1.0, 1.0, &SpeedMode::Even, None).is_empty());
        assert!(calculate_durations(f64::NAN, 10, 1.0, 1.0, &SpeedMode::Even, None).is_empty());
        assert!(calculate_durations(f64::INFINITY, 10, 1.0, 1.0, &SpeedMode::Even, None).is_empty());
    }

    #[test]
    fn test_boundary_single_image() {
        let durations = calculate_durations(15.0, 1, 5.0, 5.0, &SpeedMode::Even, None);
        assert_eq!(durations.len(), 1);
        assert_eq!(durations[0], 15.0);
    }

    #[test]
    fn test_boundary_excessive_padding_scales_down() {
        // Requested padding 500s on a 10s video
        let durations = calculate_durations(10.0, 5, 250.0, 250.0, &SpeedMode::Ramp, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 10.0).abs() < 0.001, "sum={}", sum);
        assert_eq!(durations.len(), 5);
    }

    #[test]
    fn test_boundary_large_dataset() {
        let durations = calculate_durations(3600.0, 10000, 2.0, 2.0, &SpeedMode::Ramp, None);
        let sum: f64 = durations.iter().sum();
        assert!((sum - 3600.0).abs() < 0.01, "sum={}", sum);
        assert_eq!(durations.len(), 10000);
    }

    #[test]
    fn beat_mode_places_every_cut_on_a_beat() {
        let beats = linear_beats(120.0, 0.0, 60.0);
        let levels = vec![0.5f32; beats.len()];
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &levels, main_start: 0.0, main_end: 60.0 };
        let plan = plan_pacing(60.0, 20, 3.0, 3.0, &SpeedMode::Beat, Some(&grid));
        assert_eq!(plan.beat_subdivision, Some(1));
        assert!(plan.fallback_reason.is_none());
        assert_eq!(plan.durations.len(), 20);
        let sum: f64 = plan.durations.iter().sum();
        assert!((sum - 60.0).abs() < 1e-6);
        let cuts = cuts_of(&plan.durations);
        for (cut, beat) in cuts.iter().zip([5.5, 8.5, 11.0, 14.0, 16.5, 19.0, 22.0, 24.5, 27.5, 30.0, 32.5, 35.5, 38.0, 41.0, 43.5, 46.0, 49.0, 51.5, 54.5]) {
            assert!((cut - beat).abs() < 1e-6, "cut {cut} expected {beat}");
        }
        assert_on_grid(&plan.durations, &beats, 1, (0.0, 60.0), (3.0, 3.0));
        assert!(plan.durations.iter().all(|&duration| duration > 0.0));
    }

    #[test]
    fn dense_selections_keep_every_photo_without_subdividing() {
        let beats = linear_beats(120., 0., 30.);
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &[], main_start: 0., main_end: 30. };
        for count in [51,70,100,300] {
            let plan = plan_pacing(30., count, 3., 3., &SpeedMode::Beat, Some(&grid));
            assert_eq!(plan.beat_subdivision, None);
            assert!(plan.fallback_reason.unwrap().contains("50 photos"));
            assert_eq!(plan.durations.len(), count);
            assert!((plan.durations.iter().sum::<f64>() - 30.).abs() < 1e-6);
        }
        let plan = plan_pacing(30., 50, 3., 3., &SpeedMode::Beat, Some(&grid));
        assert_on_grid(&plan.durations, &beats, 1, (0.,30.), (3.,3.));
    }

    #[test]
    fn rejects_extra_onsets() {
        let grid = BeatGrid { downbeats: &[], beats: &[0.,0.5,0.6,1.,1.5,2.,2.5,3.], levels: &[], main_start: 0., main_end: 3. };
        assert_eq!(usable_beats(3.,0.,0.,&grid).len(), 5);
    }

    #[test]
    fn beat_mode_holds_longer_with_fewer_photos() {
        let beats = linear_beats(120.0, 0.0, 60.0);
        let levels = vec![0.5f32; beats.len()];
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &levels, main_start: 0.0, main_end: 60.0 };
        let plan = plan_pacing(60.0, 3, 3.0, 3.0, &SpeedMode::Beat, Some(&grid));
        assert_eq!(plan.beat_subdivision, Some(1));
        assert_eq!(plan.durations.len(), 3);
        let cuts = cuts_of(&plan.durations);
        assert_eq!(cuts.len(), 2);
        // Every cut still lands on a beat, and photos span many beats.
        for cut in cuts {
            assert!((cut * 2.0 - (cut * 2.0).round()).abs() < 1e-6, "cut {cut}");
        }
        assert!(plan.durations[0] > 10.0 && plan.durations[1] > 10.0 && plan.durations[2] > 10.0);
    }

    #[test]
    fn beat_mode_handles_wide_range_of_photo_counts() {
        let beats = linear_beats(120.0, 0.0, 60.0);
        let levels = vec![0.5f32; beats.len()];
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &levels, main_start: 0.0, main_end: 60.0 };
        for count in [2, 3, 5, 10, 15, 20, 25, 30, 40, 60, 80, 100, 150, 200, 250, 300, 500] {
            let plan = plan_pacing(60.0, count, 3.0, 3.0, &SpeedMode::Beat, Some(&grid));
            assert_eq!(plan.durations.len(), count, "count {count}");
            let sum: f64 = plan.durations.iter().sum();
            assert!((sum - 60.0).abs() < 1e-6, "count {count} sum {sum}");
            assert!(plan.durations.iter().all(|&duration| duration > 0.0), "count {count}");
            if let Some(subdivision) = plan.beat_subdivision {
                assert_on_grid(&plan.durations, &beats, subdivision, (0.0, 60.0), (3.0, 3.0));
            } else {
                assert!(plan.fallback_reason.is_some());
            }
        }
    }

    #[test]
    fn beat_mode_respects_silent_intro_outro_and_holds() {
        let beats = linear_beats(120.0, 12.0, 72.0);
        let levels = vec![0.5f32; beats.len()];
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &levels, main_start: 12.0, main_end: 72.0 };
        let plan = plan_pacing(80.0, 20, 3.0, 3.0, &SpeedMode::Beat, Some(&grid));
        assert_eq!(plan.beat_subdivision, Some(1));
        assert_eq!(plan.durations.len(), 20);
        let cuts = cuts_of(&plan.durations);
        for cut in &cuts {
            assert!(*cut >= 12.0 - 1e-6 && *cut <= 72.0 + 1e-6, "cut {cut} outside main section");
            assert!((cut * 2.0 - (cut * 2.0).round()).abs() < 1e-6, "cut {cut} off beat");
        }
        // First photo holds through the intro; final photo holds through the outro.
        assert!(plan.durations[0] >= 12.0);
        assert!(*plan.durations.last().unwrap() >= 80.0 - 72.0);
    }

    #[test]
    fn beat_mode_follows_soundtrack_energy() {
        let beats = linear_beats(120.0, 0.0, 60.0);
        // Loud middle section, quieter intro/outro.
        let levels: Vec<f32> = beats
            .iter()
            .map(|&beat| if (15.0..=45.0).contains(&beat) { 1.0 } else { 0.1 })
            .collect();
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &levels, main_start: 0.0, main_end: 60.0 };
        let plan = plan_pacing(60.0, 40, 3.0, 3.0, &SpeedMode::Beat, Some(&grid));
        assert_eq!(plan.beat_subdivision, Some(1));
        let cuts = cuts_of(&plan.durations);
        let mut starts = vec![0.0];
        starts.extend(cuts.iter().copied());
        let mut loud_durations = Vec::new();
        for (index, &start) in starts.iter().enumerate() {
            let end = if index + 1 < starts.len() { starts[index + 1] } else { 60.0 };
            if start >= 20.0 && end <= 40.0 {
                loud_durations.push(end - start);
            }
        }
        let quiet_durations: Vec<f64> = plan.durations.iter().copied().filter(|&d| d >= 1.5).collect();
        assert!(!loud_durations.is_empty());
        let loud_average = loud_durations.iter().sum::<f64>() / loud_durations.len() as f64;
        let quiet_average = quiet_durations.iter().sum::<f64>() / quiet_durations.len() as f64;
        assert!(loud_average < quiet_average, "loud {loud_average} quiet {quiet_average}");
    }

    #[test]
    fn beat_mode_tolerates_tempo_drift_and_single_beat() {
        // Beats drifting slightly slower over time, as in a live recording.
        let mut beats = Vec::new();
        let mut time = 0.0;
        let mut period = 0.5;
        while time <= 30.0 {
            beats.push(time);
            time += period;
            period += 0.0015;
        }
        let levels = vec![0.5f32; beats.len()];
        let grid = BeatGrid { downbeats: &[], beats: &beats, levels: &levels, main_start: 0.0, main_end: 30.0 };
        let plan = plan_pacing(30.0, 25, 1.0, 1.0, &SpeedMode::Beat, Some(&grid));
        assert_eq!(plan.beat_subdivision, Some(1));
        assert_eq!(plan.durations.len(), 25);
        for cut in cuts_of(&plan.durations) {
            assert!(beats.iter().any(|beat| (beat - cut).abs() < 1e-6), "cut {cut} not on a drifted beat");
        }

        // Single detected beat can still place one cut.
        let single = [10.0];
        let single_levels = [0.5f32];
        let single_grid = BeatGrid { downbeats: &[], beats: &single, levels: &single_levels, main_start: 0.0, main_end: 30.0 };
        let plan = plan_pacing(30.0, 2, 0.0, 0.0, &SpeedMode::Beat, Some(&single_grid));
        assert_eq!(plan.beat_subdivision, Some(1));
        assert_eq!(plan.durations, vec![10.0, 20.0]);
    }

    #[test]
    fn beat_mode_falls_back_to_even_without_beats_or_grid() {
        let plan = plan_pacing(60.0, 10, 3.0, 3.0, &SpeedMode::Beat, None);
        assert_eq!(plan.beat_subdivision, None);
        assert!(plan.fallback_reason.is_some());
        assert_eq!(plan.durations.len(), 10);
        assert!((plan.durations.iter().sum::<f64>() - 60.0).abs() < 1e-6);
        // Even pace: first photo = 3 s hold + 5.4 s share, middle = 5.4 s.
        assert!((plan.durations[0] - 8.4).abs() < 1e-6);
        assert!((plan.durations[1] - 5.4).abs() < 1e-6);

        let empty: [f64; 0] = [];
        let empty_levels: [f32; 0] = [];
        let grid = BeatGrid { downbeats: &[], beats: &empty, levels: &empty_levels, main_start: 0.0, main_end: 60.0 };
        let plan = plan_pacing(60.0, 10, 3.0, 3.0, &SpeedMode::Beat, Some(&grid));
        assert_eq!(plan.beat_subdivision, None);
        assert!(plan.fallback_reason.is_some());
        assert_eq!(plan.durations.len(), 10);
    }
}
