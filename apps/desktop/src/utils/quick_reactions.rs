use std::collections::HashSet;

use mutualzz_client::{MessagePreferences, RestClient};
use mutualzz_protocol::{Expression, ReactionEmoji};

use crate::stores::expression_store::{self, ExpressionLookup};
use crate::stores::recent_emoji_store::RecentEmoji;
use crate::utils::emojis::emoji_picker_data::PickerEmoji;
use crate::utils::emojis::{find_emoji_by_unified, sheet_position, unified_for, unified_to_emoji};

pub const TOOLBAR_QUICK_REACTION_LIMIT: usize = 3;
pub const MENU_QUICK_REACTION_LIMIT: usize = 4;
const CUSTOM_PREFIX: &str = "custom:";

#[derive(Clone)]
pub enum QuickReactionKind {
    Standard {
        emoji: &'static PickerEmoji,
        tone: Option<&'static str>,
        sheet_x: u16,
        sheet_y: u16,
    },
    Custom {
        expression: Expression,
        url: String,
    },
}

#[derive(Clone)]
pub struct QuickReactionItem {
    pub key: String,
    pub title: String,
    pub kind: QuickReactionKind,
}

impl QuickReactionItem {
    pub fn reaction(&self) -> ReactionEmoji {
        match &self.kind {
            QuickReactionKind::Standard { emoji, tone, .. } => ReactionEmoji::Unicode {
                value: unified_to_emoji(unified_for(emoji, *tone)),
            },
            QuickReactionKind::Custom { expression, .. } => ReactionEmoji::Expression {
                expression: expression.clone(),
            },
        }
    }
}

fn skin_tone_for(emoji: &PickerEmoji, tone: &str) -> Option<&'static str> {
    emoji
        .skin_variations
        .iter()
        .find(|variation| variation.tone == tone)
        .map(|variation| variation.tone)
}

fn standard_item(unified: &str, tone: Option<&str>) -> Option<QuickReactionItem> {
    let (emoji, _variation_tone) = find_emoji_by_unified(unified)?;
    let tone = tone.and_then(|tone| skin_tone_for(emoji, tone));
    let (sheet_x, sheet_y) = sheet_position(emoji, tone);
    Some(QuickReactionItem {
        key: format!("{}:{}", emoji.unified, tone.unwrap_or_default()),
        title: emoji.name.to_owned(),
        kind: QuickReactionKind::Standard {
            emoji,
            tone,
            sheet_x,
            sheet_y,
        },
    })
}

fn resolve_key(key: &str, rest: &RestClient, cx: &mut gpui::App) -> Option<QuickReactionItem> {
    if key.is_empty() {
        return None;
    }
    if let Some(expression_id) = key.strip_prefix(CUSTOM_PREFIX) {
        let ExpressionLookup::Found(expression) = expression_store::lookup(expression_id, rest, cx)
        else {
            return None;
        };
        return Some(QuickReactionItem {
            key: format!("{CUSTOM_PREFIX}{expression_id}"),
            title: expression.name.clone(),
            kind: QuickReactionKind::Custom {
                url: rest.expression_url(&expression),
                expression,
            },
        });
    }
    let (unified, tone) = key.split_once(':').unwrap_or((key, ""));
    standard_item(unified, (!tone.is_empty()).then_some(tone))
}

pub fn quick_reaction_items(
    preferences: &MessagePreferences,
    recents: &[RecentEmoji],
    rest: &RestClient,
    limit: usize,
    cx: &mut gpui::App,
) -> Vec<QuickReactionItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let favorites = preferences
        .quick_reaction_emojis
        .iter()
        .chain(preferences.favorite_emojis.iter());
    for key in favorites {
        if items.len() >= limit {
            return items;
        }
        if let Some(item) = resolve_key(key, rest, cx)
            && seen.insert(item.key.clone())
        {
            items.push(item);
        }
    }
    for recent in recents {
        if items.len() >= limit {
            break;
        }
        if let Some(item) = standard_item(&recent.unified, recent.skin_tone.as_deref())
            && seen.insert(item.key.clone())
        {
            items.push(item);
        }
    }
    items
}
