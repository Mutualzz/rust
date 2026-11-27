use gpui::SharedString;
use mutualzz_ui::TooltipProps;

use crate::components::paper::embossed;

const TOOLTIP_ELEVATION: i8 = 2;
const TOOLTIP_ELEVATION_EMBOSSED: i8 = 5;

pub fn props(title: impl Into<SharedString>) -> TooltipProps {
    TooltipProps {
        elevation: embossed(TOOLTIP_ELEVATION_EMBOSSED, TOOLTIP_ELEVATION),
        ..TooltipProps::new(title)
    }
}
