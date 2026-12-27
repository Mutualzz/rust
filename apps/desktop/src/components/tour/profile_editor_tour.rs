use super::product_tour::{TourPlacement, TourStop};

pub const PROFILE_EDITOR_TOUR_STOPS_KEY: &str = "tour.profileEditor";
pub const PROFILE_EDITOR_TOUR_READY_TARGET: &str = "profile-canvas";

pub const PROFILE_EDITOR_TOUR_STOPS: [TourStop; 7] = [
    TourStop {
        target: "profile-add",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "profile-layers",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "profile-page",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "profile-history",
        placement: TourPlacement::Right,
    },
    TourStop {
        target: "profile-canvas",
        placement: TourPlacement::Inside,
    },
    TourStop {
        target: "profile-toolbar",
        placement: TourPlacement::Bottom,
    },
    TourStop {
        target: "profile-save",
        placement: TourPlacement::Bottom,
    },
];
