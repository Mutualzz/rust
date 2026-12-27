use serde::{Deserialize, Serialize};

use crate::query::QueryKey;

pub const SPACE_RULES_MAX: usize = 16;
pub const SPACE_RULE_MAX_LENGTH: usize = 300;
pub const SPACE_RULES_STALE_SECS: u64 = 60;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpaceRules {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub rules: Vec<String>,
}

pub fn space_rules_query_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space-rules", space_id])
}

pub fn trimmed_rules(rules: &[String]) -> Vec<String> {
    rules.iter().map(|rule| rule.trim().to_owned()).collect()
}

pub fn has_empty_rule(rules: &[String]) -> bool {
    rules.iter().any(|rule| rule.trim().is_empty())
}

pub fn can_enable_rules(rules: &[String]) -> bool {
    !rules.is_empty() && !has_empty_rule(rules)
}

pub fn can_save_rules(enabled: bool, rules: &[String]) -> bool {
    !has_empty_rule(rules) && (!enabled || can_enable_rules(rules))
}

pub fn enabled_after_removing(enabled: bool, remaining_rules: usize) -> bool {
    enabled && remaining_rules > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn rules_need_text_before_screening_can_turn_on() {
        assert!(!can_enable_rules(&[]));
        assert!(!can_enable_rules(&rules(&["Be kind", "  "])));
        assert!(can_enable_rules(&rules(&["Be kind"])));
    }

    #[test]
    fn empty_rules_block_saving_even_when_screening_is_off() {
        assert!(can_save_rules(false, &[]));
        assert!(!can_save_rules(false, &rules(&[""])));
        assert!(!can_save_rules(true, &[]));
        assert!(can_save_rules(true, &rules(&["No spam"])));
    }

    #[test]
    fn removing_the_last_rule_turns_screening_off() {
        assert!(!enabled_after_removing(true, 0));
        assert!(enabled_after_removing(true, 2));
        assert!(!enabled_after_removing(false, 2));
    }
}
