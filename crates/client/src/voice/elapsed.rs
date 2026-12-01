use mutualzz_protocol::VoiceState;

pub fn format_voice_elapsed(elapsed_ms: i64) -> String {
    let total_seconds = (elapsed_ms / 1000).max(0);
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn channel_occupied_at<'state>(
    states: impl IntoIterator<Item = &'state VoiceState>,
) -> Option<i64> {
    states
        .into_iter()
        .filter_map(|state| state.joined_at)
        .filter(|joined_at| *joined_at > 0)
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_shows_hours_only_when_needed() {
        assert_eq!(format_voice_elapsed(0), "0:00");
        assert_eq!(format_voice_elapsed(65_999), "1:05");
        assert_eq!(format_voice_elapsed(3_725_000), "1:02:05");
        assert_eq!(format_voice_elapsed(-5_000), "0:00");
    }

    #[test]
    fn occupied_at_is_the_earliest_positive_join() {
        let state = |joined_at: Option<i64>| VoiceState {
            user_id: "1".to_owned(),
            space_id: None,
            channel_id: Some("voice".to_owned()),
            self_mute: false,
            self_deaf: false,
            self_video: false,
            self_stream: false,
            space_mute: false,
            space_deaf: false,
            session_id: String::new(),
            updated_at: None,
            joined_at,
            client: None,
        };
        let states = [
            state(Some(30)),
            state(Some(0)),
            state(None),
            state(Some(20)),
        ];
        assert_eq!(channel_occupied_at(&states), Some(20));
        assert_eq!(channel_occupied_at(&[state(None)]), None);
    }
}
