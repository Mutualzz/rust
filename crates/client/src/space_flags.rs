use mutualzz_protocol::{SPACE_FLAG_OFFICIAL, SPACE_FLAG_PARTNERED, SPACE_FLAG_VERIFIED, Space};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceBadge {
    Official,
    Partnered,
    Verified,
}

const SPACE_BADGES: [(SpaceBadge, u64); 3] = [
    (SpaceBadge::Official, SPACE_FLAG_OFFICIAL),
    (SpaceBadge::Partnered, SPACE_FLAG_PARTNERED),
    (SpaceBadge::Verified, SPACE_FLAG_VERIFIED),
];

pub fn space_badge(flags: u64) -> Option<SpaceBadge> {
    SPACE_BADGES
        .iter()
        .find(|(_badge, bit)| flags & bit != 0)
        .map(|(badge, _bit)| *badge)
}

pub fn can_space_use_vanity(flags: u64) -> bool {
    flags & (SPACE_FLAG_OFFICIAL | SPACE_FLAG_PARTNERED) != 0
}

pub fn active_vanity_code(space: &Space) -> Option<&str> {
    space
        .vanity_code
        .as_deref()
        .filter(|_| can_space_use_vanity(space.flag_bits()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_badge_wins() {
        assert_eq!(space_badge(0), None);
        assert_eq!(
            space_badge(SPACE_FLAG_VERIFIED | SPACE_FLAG_PARTNERED),
            Some(SpaceBadge::Partnered)
        );
        assert_eq!(
            space_badge(SPACE_FLAG_PARTNERED | SPACE_FLAG_OFFICIAL),
            Some(SpaceBadge::Official)
        );
    }

    #[test]
    fn verified_alone_does_not_unlock_vanity() {
        assert!(!can_space_use_vanity(SPACE_FLAG_VERIFIED));
        assert!(can_space_use_vanity(SPACE_FLAG_OFFICIAL));
        assert!(can_space_use_vanity(SPACE_FLAG_PARTNERED));
    }
}
