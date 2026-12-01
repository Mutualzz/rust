use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{AnyElement, App, Bounds, Pixels, Point, Window};

use super::member_row::VoiceChannelMember;

const ACTIVATION_DISTANCE: f32 = 8.0;

pub type ChannelRowBounds = Rc<RefCell<HashMap<String, Bounds<Pixels>>>>;
pub type VoiceMemberDragBegin = Rc<dyn Fn(VoiceMemberDrag, &mut Window, &mut App)>;

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceMemberDrag {
    pub user_id: String,
    pub channel_id: String,
    origin: Point<Pixels>,
    current: Point<Pixels>,
    row: Bounds<Pixels>,
    active: bool,
}

impl VoiceMemberDrag {
    pub fn new(
        user_id: String,
        channel_id: String,
        position: Point<Pixels>,
        row: Bounds<Pixels>,
    ) -> Self {
        Self {
            user_id,
            channel_id,
            origin: position,
            current: position,
            row,
            active: false,
        }
    }

    pub fn move_to(&mut self, position: Point<Pixels>) {
        self.current = position;
        let distance = self.current - self.origin;
        if f32::from(distance.x).hypot(f32::from(distance.y)) >= ACTIVATION_DISTANCE {
            self.active = true;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn overlay_bounds(&self) -> Bounds<Pixels> {
        Bounds {
            origin: self.row.origin + (self.current - self.origin),
            size: self.row.size,
        }
    }

    pub fn drop_channel<'rows>(&self, rows: &[VoiceDropRow<'rows>]) -> Option<&'rows str> {
        if !self.active {
            return None;
        }
        drop_channel(self.current, self.overlay_bounds().center(), rows)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceDropRow<'rows> {
    pub channel_id: &'rows str,
    pub is_voice: bool,
    pub bounds: Bounds<Pixels>,
}

fn drop_channel<'rows>(
    pointer: Point<Pixels>,
    overlay_center: Point<Pixels>,
    rows: &[VoiceDropRow<'rows>],
) -> Option<&'rows str> {
    if let Some(row) = rows
        .iter()
        .find(|row| row.is_voice && row.bounds.contains(&pointer))
    {
        return Some(row.channel_id);
    }
    let distance = |row: &VoiceDropRow| {
        let delta = row.bounds.center() - overlay_center;
        f32::from(delta.x).hypot(f32::from(delta.y))
    };
    rows.iter()
        .min_by(|first, second| distance(first).total_cmp(&distance(second)))
        .filter(|row| row.is_voice)
        .map(|row| row.channel_id)
}

pub struct VoiceMemberOverlay {
    pub member: VoiceChannelMember,
    pub bounds: Bounds<Pixels>,
}

pub struct ChannelListVoiceDrag {
    pub on_begin: VoiceMemberDragBegin,
    pub dragging_user_id: Option<String>,
    pub over_channel_id: Option<String>,
    pub overlay: Option<VoiceMemberOverlay>,
    pub row_bounds: ChannelRowBounds,
    pub capture: Option<AnyElement>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn row(channel_id: &'static str, is_voice: bool, top: f32) -> VoiceDropRow<'static> {
        VoiceDropRow {
            channel_id,
            is_voice,
            bounds: Bounds::new(point(px(0.0), px(top)), size(px(200.0), px(40.0))),
        }
    }

    fn rows() -> Vec<VoiceDropRow<'static>> {
        vec![
            row("text", false, 0.0),
            row("voice-one", true, 40.0),
            row("voice-two", true, 80.0),
        ]
    }

    fn drag() -> VoiceMemberDrag {
        VoiceMemberDrag::new(
            "user".to_owned(),
            "voice-one".to_owned(),
            point(px(20.0), px(60.0)),
            Bounds::new(point(px(10.0), px(50.0)), size(px(180.0), px(32.0))),
        )
    }

    #[test]
    fn drags_start_past_the_activation_distance() {
        let mut drag = drag();
        drag.move_to(point(px(20.0), px(66.0)));
        assert!(!drag.is_active());
        assert_eq!(drag.drop_channel(&rows()), None);
        drag.move_to(point(px(20.0), px(100.0)));
        assert!(drag.is_active());
        assert_eq!(drag.drop_channel(&rows()), Some("voice-two"));
        assert_eq!(
            drag.overlay_bounds().origin,
            point(px(10.0), px(90.0)),
            "the overlay follows the pointer"
        );
    }

    #[test]
    fn a_voice_channel_under_the_pointer_wins() {
        let center_on_text = point(px(100.0), px(20.0));
        assert_eq!(
            drop_channel(point(px(20.0), px(50.0)), center_on_text, &rows()),
            Some("voice-one")
        );
    }

    #[test]
    fn otherwise_the_closest_row_must_be_a_voice_channel() {
        let outside = point(px(400.0), px(400.0));
        assert_eq!(
            drop_channel(outside, point(px(100.0), px(20.0)), &rows()),
            None
        );
        assert_eq!(
            drop_channel(outside, point(px(100.0), px(150.0)), &rows()),
            Some("voice-two")
        );
    }
}
