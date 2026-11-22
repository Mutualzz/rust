use std::ops::Range;
use std::rc::Rc;

use gpui::{App, Global, Hsla, TextRun, UnderlineStyle, hsla, px};

type Checker = Rc<dyn Fn(&str) -> Vec<Range<usize>>>;

const MISSPELLING_THICKNESS: f32 = 1.0;

struct SpellcheckProvider {
    check: Checker,
    enabled: bool,
    generation: u64,
}

impl Global for SpellcheckProvider {}

pub fn set_spellcheck_provider(cx: &mut App, check: impl Fn(&str) -> Vec<Range<usize>> + 'static) {
    let enabled = cx
        .try_global::<SpellcheckProvider>()
        .is_none_or(|provider| provider.enabled);
    cx.set_global(SpellcheckProvider {
        check: Rc::new(check),
        enabled,
        generation: 0,
    });
}

pub fn set_spellcheck_enabled(cx: &mut App, enabled: bool) {
    if let Some(provider) = cx.try_global::<SpellcheckProvider>()
        && provider.enabled == enabled
    {
        return;
    }
    if cx.has_global::<SpellcheckProvider>() {
        let provider = cx.global_mut::<SpellcheckProvider>();
        provider.enabled = enabled;
        provider.generation += 1;
        cx.refresh_windows();
    }
}

pub fn invalidate_spellcheck(cx: &mut App) {
    if cx.has_global::<SpellcheckProvider>() {
        cx.global_mut::<SpellcheckProvider>().generation += 1;
        cx.refresh_windows();
    }
}

pub(crate) fn spellcheck_generation(cx: &App) -> Option<u64> {
    cx.try_global::<SpellcheckProvider>()
        .filter(|provider| provider.enabled)
        .map(|provider| provider.generation)
}

pub(crate) fn check_text(text: &str, cx: &App) -> Vec<Range<usize>> {
    match cx.try_global::<SpellcheckProvider>() {
        Some(provider) if provider.enabled && !text.is_empty() => (provider.check)(text),
        _ => Vec::new(),
    }
}

fn misspelling_color() -> Hsla {
    hsla(0.0, 1.0, 0.5, 1.0)
}

pub(crate) fn decorated_runs(
    base: &TextRun,
    total: usize,
    marked: Option<&Range<usize>>,
    misspelled: &[Range<usize>],
) -> Vec<TextRun> {
    let mut boundaries = vec![0, total];
    for range in marked.into_iter().chain(misspelled.iter()) {
        boundaries.push(range.start.min(total));
        boundaries.push(range.end.min(total));
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .filter(|pair| pair[1] > pair[0])
        .map(|pair| {
            let (start, end) = (pair[0], pair[1]);
            let inside = |range: &Range<usize>| range.start <= start && end <= range.end;
            let underline = if marked.is_some_and(inside) {
                Some(UnderlineStyle {
                    color: Some(base.color),
                    thickness: px(1.0),
                    wavy: false,
                })
            } else if misspelled.iter().any(inside) {
                Some(UnderlineStyle {
                    color: Some(misspelling_color()),
                    thickness: px(MISSPELLING_THICKNESS),
                    wavy: true,
                })
            } else {
                None
            };
            TextRun {
                len: end - start,
                underline,
                ..base.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_run() -> TextRun {
        TextRun {
            len: 0,
            font: gpui::font("Rubik"),
            letter_spacing: Default::default(),
            color: hsla(0.0, 0.0, 1.0, 1.0),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    #[test]
    fn misspelled_words_get_wavy_runs_and_lengths_add_up() {
        let runs = decorated_runs(&base_run(), 15, None, std::slice::from_ref(&(4..9)));
        assert_eq!(
            runs.iter().map(|run| run.len).collect::<Vec<_>>(),
            vec![4, 5, 6]
        );
        assert!(runs[1].underline.is_some_and(|underline| underline.wavy));
        assert!(runs[0].underline.is_none());
    }

    #[test]
    fn composition_underline_wins_over_misspelling() {
        let runs = decorated_runs(
            &base_run(),
            10,
            Some(&(0..10)),
            std::slice::from_ref(&(2..5)),
        );
        assert!(
            runs.iter()
                .all(|run| run.underline.is_some_and(|underline| !underline.wavy))
        );
    }
}
