#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
}

const SM_MIN_WIDTH: f32 = 600.0;
const MD_MIN_WIDTH: f32 = 900.0;
const LG_MIN_WIDTH: f32 = 1200.0;
const XL_MIN_WIDTH: f32 = 1536.0;

pub fn breakpoint_for_width(width: f32) -> Breakpoint {
    if width >= XL_MIN_WIDTH {
        Breakpoint::Xl
    } else if width >= LG_MIN_WIDTH {
        Breakpoint::Lg
    } else if width >= MD_MIN_WIDTH {
        Breakpoint::Md
    } else if width >= SM_MIN_WIDTH {
        Breakpoint::Sm
    } else {
        Breakpoint::Xs
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Responsive<Value: Copy> {
    pub xs: Value,
    pub sm: Option<Value>,
    pub md: Option<Value>,
    pub lg: Option<Value>,
    pub xl: Option<Value>,
}

impl<Value: Copy> Responsive<Value> {
    pub const fn new(xs: Value) -> Self {
        Self {
            xs,
            sm: None,
            md: None,
            lg: None,
            xl: None,
        }
    }

    pub fn resolve(&self, breakpoint: Breakpoint) -> Value {
        let candidates = [
            (Breakpoint::Xl, self.xl),
            (Breakpoint::Lg, self.lg),
            (Breakpoint::Md, self.md),
            (Breakpoint::Sm, self.sm),
        ];
        candidates
            .into_iter()
            .filter(|(candidate, _)| *candidate <= breakpoint)
            .find_map(|(_, value)| value)
            .unwrap_or(self.xs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_match_ui_core_values() {
        assert_eq!(breakpoint_for_width(599.0), Breakpoint::Xs);
        assert_eq!(breakpoint_for_width(600.0), Breakpoint::Sm);
        assert_eq!(breakpoint_for_width(1100.0), Breakpoint::Md);
        assert_eq!(breakpoint_for_width(1536.0), Breakpoint::Xl);
    }

    #[test]
    fn missing_breakpoints_inherit_the_closest_smaller_value() {
        let max_width = Responsive {
            xs: 100.0,
            sm: Some(500.0),
            md: Some(520.0),
            lg: Some(600.0),
            xl: None,
        };
        assert_eq!(max_width.resolve(Breakpoint::Xs), 100.0);
        assert_eq!(max_width.resolve(Breakpoint::Md), 520.0);
        assert_eq!(max_width.resolve(Breakpoint::Xl), 600.0);
    }
}
