use gpui::SharedString;
use mutualzz_ui::TooltipProps;

use crate::components::paper::embossed;

const TOOLTIP_ELEVATION: u8 = 2;
const TOOLTIP_ELEVATION_EMBOSSED: u8 = 5;

pub fn props(title: impl Into<SharedString>) -> TooltipProps {
    TooltipProps {
        elevation: embossed(TOOLTIP_ELEVATION_EMBOSSED, TOOLTIP_ELEVATION),
        ..TooltipProps::new(title)
    }
}
