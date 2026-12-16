use crate::forums::ForumReactionValue;

pub const SOUND_MAX_BYTES: usize = 100 * 1024 * 1024;
pub const SOUND_MAX_DURATION_MS: f32 = 5200.0;
pub const STICKER_MAX_BYTES: usize = 2 * 1024 * 1024;
pub const STICKER_MAX_DIMENSION: f32 = 320.0;
pub const STICKER_DESCRIPTION_MAX_LENGTH: usize = 100;
pub const WAVEFORM_BARS: usize = 96;
pub const WAVEFORM_MAX_BYTES: usize = 20 * 1024 * 1024;
pub const ZOOM_VIEW_MS: f32 = 15_000.0;
pub const POSITION_STEP_MS: f32 = 100.0;
pub const TRIM_STEP_MS: f32 = 10.0;
pub const TRIM_MIN_GAP_MS: f32 = 100.0;

pub fn format_seconds(milliseconds: f32) -> String {
    format!("{:.2}", milliseconds / 1000.0)
}

pub fn first_channel(samples: &[f32], channels: u16) -> Vec<f32> {
    samples
        .iter()
        .step_by(usize::from(channels.max(1)))
        .copied()
        .collect()
}

pub fn waveform_peaks(
    samples: &[f32],
    sample_rate: u32,
    from_ms: f32,
    to_ms: f32,
    bars: usize,
) -> Vec<f32> {
    let rate = sample_rate as f32;
    let first_sample = ((from_ms / 1000.0) * rate).floor().max(0.0) as usize;
    let last_sample = (((to_ms / 1000.0) * rate).ceil() as usize).min(samples.len());
    let samples_per_bar = (last_sample.saturating_sub(first_sample) / bars.max(1)).max(1);
    let peaks: Vec<f32> = (0..bars)
        .map(|bar| {
            let bar_start = first_sample + bar * samples_per_bar;
            let bar_end = (bar_start + samples_per_bar).min(last_sample);
            samples
                .get(bar_start..bar_end.max(bar_start))
                .unwrap_or_default()
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
        })
        .collect();
    let loudest = peaks.iter().copied().fold(0.0001_f32, f32::max);
    peaks.into_iter().map(|peak| peak / loudest).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundTrim {
    pub duration_ms: f32,
    pub view_start: f32,
    pub start: f32,
    pub end: f32,
}

impl SoundTrim {
    pub fn new(duration_ms: f32) -> Self {
        Self {
            duration_ms,
            view_start: 0.0,
            start: 0.0,
            end: duration_ms.min(SOUND_MAX_DURATION_MS),
        }
    }

    pub fn is_zoomed(&self) -> bool {
        self.duration_ms > ZOOM_VIEW_MS
    }

    pub fn view_min(&self) -> f32 {
        if self.is_zoomed() {
            self.view_start
        } else {
            0.0
        }
    }

    pub fn view_max(&self) -> f32 {
        if self.is_zoomed() {
            self.view_start + ZOOM_VIEW_MS
        } else {
            self.duration_ms
        }
    }

    pub fn selected_ms(&self) -> f32 {
        self.end - self.start
    }

    pub fn is_trimmed(&self) -> bool {
        self.start > 0.0 || self.end < self.duration_ms
    }

    pub fn exceeds_max(&self) -> bool {
        self.duration_ms > SOUND_MAX_DURATION_MS
    }

    pub fn change(&mut self, values: [f32; 2]) -> bool {
        let moved_start = values[0] != self.start;
        let [mut trim_start, mut trim_end] = values;
        if moved_start {
            trim_start = trim_start.min(trim_end - TRIM_MIN_GAP_MS);
            if trim_end - trim_start > SOUND_MAX_DURATION_MS {
                trim_end = trim_start + SOUND_MAX_DURATION_MS;
            }
        } else {
            trim_end = trim_end.max(trim_start + TRIM_MIN_GAP_MS);
            if trim_end - trim_start > SOUND_MAX_DURATION_MS {
                trim_start = trim_end - SOUND_MAX_DURATION_MS;
            }
        }
        trim_start = trim_start.max(self.view_min());
        trim_end = trim_end.min(self.view_max());
        if trim_start == self.start && trim_end == self.end {
            return false;
        }
        self.start = trim_start;
        self.end = trim_end;
        true
    }

    pub fn move_view(&mut self, view_start: f32) -> bool {
        let shift = view_start - self.view_start;
        if shift == 0.0 {
            return false;
        }
        self.view_start = view_start;
        self.start += shift;
        self.end += shift;
        true
    }
}

pub fn is_custom_emoji_tag(tags: &str) -> bool {
    tags.len() >= 5 && tags.chars().all(|character| character.is_ascii_digit())
}

pub fn related_emoji_from_tags(tags: Option<&str>) -> Option<ForumReactionValue> {
    let tags = tags.filter(|tags| !tags.is_empty())?;
    Some(if is_custom_emoji_tag(tags) {
        ForumReactionValue {
            emoji_id: Some(tags.to_owned()),
            emoji_name: None,
        }
    } else {
        ForumReactionValue {
            emoji_id: None,
            emoji_name: Some(tags.to_owned()),
        }
    })
}

pub fn emoji_tag(value: Option<&ForumReactionValue>) -> Option<String> {
    let value = value?;
    value.emoji_id.clone().or_else(|| value.emoji_name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_sounds_start_fully_selected() {
        let trim = SoundTrim::new(3000.0);
        assert_eq!((trim.start, trim.end), (0.0, 3000.0));
        assert!(!trim.is_trimmed());
        assert!(!trim.is_zoomed());
    }

    #[test]
    fn long_sounds_cap_the_selection_and_zoom() {
        let mut trim = SoundTrim::new(30_000.0);
        assert_eq!(trim.end, SOUND_MAX_DURATION_MS);
        assert!(trim.is_zoomed());
        assert_eq!(trim.view_max(), ZOOM_VIEW_MS);
        assert!(trim.change([0.0, 9000.0]));
        assert_eq!(trim.start, 9000.0 - SOUND_MAX_DURATION_MS);
        assert_eq!(trim.end, 9000.0);
        assert!(trim.move_view(1000.0));
        assert_eq!(trim.start, 10_000.0 - SOUND_MAX_DURATION_MS);
        assert_eq!(trim.view_min(), 1000.0);
    }

    #[test]
    fn handles_keep_the_minimum_gap() {
        let mut trim = SoundTrim::new(3000.0);
        assert!(trim.change([2950.0, 3000.0]));
        assert_eq!(trim.start, 2900.0);
        assert!(!trim.change([2900.0, 2910.0]));
        assert_eq!(trim.end, 3000.0);
        assert!(trim.change([1000.0, 3000.0]));
        assert!(trim.change([1000.0, 1050.0]));
        assert_eq!(trim.end, 1100.0);
    }

    #[test]
    fn peaks_are_normalized_per_bar() {
        let samples = [0.0, 0.5, -1.0, 0.25];
        let peaks = waveform_peaks(&samples, 1000, 0.0, 4.0, 2);
        assert_eq!(peaks, vec![0.5, 1.0]);
        assert_eq!(first_channel(&[1.0, 2.0, 3.0, 4.0], 2), vec![1.0, 3.0]);
    }

    #[test]
    fn related_emoji_tags_round_trip() {
        let custom = related_emoji_from_tags(Some("123456789")).unwrap();
        assert_eq!(custom.emoji_id.as_deref(), Some("123456789"));
        let unicode = related_emoji_from_tags(Some("😀")).unwrap();
        assert_eq!(emoji_tag(Some(&unicode)).as_deref(), Some("😀"));
        assert!(related_emoji_from_tags(Some("")).is_none());
        assert_eq!(format_seconds(1234.0), "1.23");
    }
}
