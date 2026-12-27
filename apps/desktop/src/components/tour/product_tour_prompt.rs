use super::product_tour::{TourPlacement, TourStop};

pub const MAIN_TOUR_STOPS_KEY: &str = "tour.stops";
pub const MAIN_TOUR_READY_TARGET: &str = "direct-messages";

pub const MAIN_TOUR_STOPS: [TourStop; 6] = [
    TourStop {
        target: "space-rail",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "direct-messages",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "create-explore",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "channel-list",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "inbox",
        placement: TourPlacement::Bottom,
    },
    TourStop {
        target: "settings",
        placement: TourPlacement::Top,
    },
];
