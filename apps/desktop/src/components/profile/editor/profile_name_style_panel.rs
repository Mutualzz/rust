use mutualzz_i18n::t;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Entity, FontWeight, Pixels, SharedString, Window, div, prelude::*, px,
};
use mutualzz_protocol::DisplayNameStyle;
use mutualzz_ui::{
    ActiveTheme, InputColor, InputColorProps, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::profile::display_name::profile_display_name;
use crate::components::profile::editor::compact_font_picker::CompactFontPicker;
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

const EFFECTS_WITH_COLOR: [&str; 4] = ["glow", "neon", "shadow", "outline"];
const EFFECTS: [(&str, &str); 7] = [
    ("none", "settings:profile.inspector.appearance.effects.none"),
    ("glow", "settings:profile.inspector.appearance.effects.glow"),
    ("neon", "settings:profile.inspector.appearance.effects.neon"),
    (
        "shadow",
        "settings:profile.inspector.appearance.effects.shadow",
    ),
    (
        "outline",
        "settings:profile.inspector.appearance.effects.outline",
    ),
    (
        "shimmer",
        "settings:profile.inspector.appearance.effects.shimmer",
    ),
    (
        "rainbow",
        "settings:profile.inspector.appearance.effects.rainbow",
    ),
];
const EFFECT_COLUMNS: usize = 4;
const EFFECT_GAP: f32 = 1.0;
const EFFECT_RADIUS: f32 = 8.0;
const EFFECT_PREVIEW_SIZE: f32 = 18.0;
const PREVIEW_RADIUS: f32 = 8.0;
const DEFAULT_COLOR: &str = "#ffffff";
const DISABLED_OPACITY: f32 = 0.6;

#[derive(IntoElement)]
struct NamePreview {
    text: SharedString,
    style: Option<DisplayNameStyle>,
    font_size: Option<Pixels>,
    level: Option<TypographyLevel>,
    bold: bool,
    font_family: Option<SharedString>,
    opened_at: Instant,
}

impl RenderOnce for NamePreview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let font_size = self.font_size;
        let level = self.level;
        let bold = self.bold;
        let font_family = self.font_family.clone();
        profile_display_name(
            &self.text,
            self.style.as_ref(),
            Some(self.opened_at),
            None,
            move || {
                div()
                    .when_some(level, |name, level| name.typography(level))
                    .when_some(font_size, |name, size| name.text_size(size))
                    .when(bold, |name| name.font_weight(FontWeight::BOLD))
                    .when_some(font_family.clone(), |name, family| name.font_family(family))
            },
            window,
            cx,
        )
    }
}

pub type NameStyleChange = Rc<dyn Fn(Option<DisplayNameStyle>, &mut App)>;

pub struct NameStylePanelProps {
    pub id: SharedString,
    pub value: Option<DisplayNameStyle>,
    pub on_change: NameStyleChange,
    pub display_name: String,
    pub owner_id: Option<String>,
    pub opened_at: Instant,
    pub rest: mutualzz_client::RestClient,
    pub show_font: bool,
    pub disabled: bool,
}

fn update_style(
    value: &Option<DisplayNameStyle>,
    on_change: &NameStyleChange,
    cx: &mut App,
    patch: impl FnOnce(&mut DisplayNameStyle),
) {
    let mut next = value.clone().unwrap_or_default();
    patch(&mut next);
    let empty = |value: &Option<String>| value.as_deref().is_none_or(str::is_empty);
    let next = (!(empty(&next.color)
        && empty(&next.font)
        && empty(&next.effect)
        && empty(&next.effect_color)))
    .then_some(next);
    on_change(next, cx);
}

struct ColorFieldProps<'a> {
    id: SharedString,
    label: &'a str,
    hint: &'a str,
    current: Option<String>,
    allow_gradient: bool,
    apply: fn(&mut DisplayNameStyle, Option<String>),
}

fn color_field(
    field: ColorFieldProps,
    value: &Option<DisplayNameStyle>,
    on_change: &NameStyleChange,
    cx: &App,
) -> AnyElement {
    let apply = field.apply;
    let reset_value = value.clone();
    let reset_change = on_change.clone();
    let change_value = value.clone();
    let change_change = on_change.clone();
    let on_reset: Option<InspectorAction> = field
        .current
        .as_deref()
        .is_some_and(|current| !current.is_empty())
        .then(|| {
            Rc::new(move |_window: &mut Window, cx: &mut App| {
                update_style(&reset_value, &reset_change, cx, |style| apply(style, None))
            }) as InspectorAction
        });
    profile_inspector_field(
        InspectorField::new(field.id.clone(), field.label)
            .hint(field.hint)
            .on_reset(on_reset),
        Some(
            InputColor::new(
                SharedString::from(format!("{}-input", field.id)),
                field.current.unwrap_or_else(|| DEFAULT_COLOR.to_owned()),
                InputColorProps {
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    allow_gradient: field.allow_gradient,
                    ..InputColorProps::default()
                },
            )
            .on_change(move |color, _window, cx| {
                if color.is_empty() {
                    return;
                }
                let color = color.to_string();
                update_style(&change_value, &change_change, cx, |style| {
                    apply(style, Some(color))
                });
            })
            .into_any_element(),
        ),
        cx,
    )
}

pub fn profile_name_style_panel(
    state: &Entity<ProfileEditorState>,
    value: Option<DisplayNameStyle>,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let account = snapshot
        .client_state
        .as_ref()
        .and_then(|client_state| client_state.read(cx).current_user.clone());
    let change_state = state.clone();
    name_style_panel(
        NameStylePanelProps {
            id: "name-style".into(),
            value,
            on_change: Rc::new(move |next, cx| {
                change_state.update(cx, |state, cx| {
                    state.update_draft(cx, |draft| draft.display_name_style = next);
                });
            }),
            display_name: account
                .as_ref()
                .map(|account| account.display_name().to_owned())
                .unwrap_or_default(),
            owner_id: account.as_ref().map(|account| account.id.clone()),
            opened_at: snapshot.opened_at,
            rest: snapshot.rest().clone(),
            show_font: true,
            disabled: false,
        },
        cx,
    )
}

pub fn name_style_panel(props: NameStylePanelProps, cx: &App) -> AnyElement {
    let NameStylePanelProps {
        id,
        value,
        on_change,
        display_name,
        owner_id,
        opened_at,
        rest,
        show_font,
        disabled,
    } = props;
    let name_font = value
        .as_ref()
        .and_then(|style| style.font.as_deref())
        .and_then(|font| {
            crate::stores::font_store::resolved_family(Some(font), owner_id.as_deref(), cx)
        });
    let effect = value
        .as_ref()
        .and_then(|style| style.effect.clone())
        .filter(|effect| !effect.is_empty());
    let show_effect_color = effect
        .as_deref()
        .is_some_and(|effect| EFFECTS_WITH_COLOR.contains(&effect));
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let neutral = theme.colors.neutral;

    let effect_buttons: Vec<AnyElement> = EFFECTS
        .iter()
        .map(|(option, label)| {
            let option = *option;
            let selected = match option {
                "none" => effect.is_none(),
                other => effect.as_deref() == Some(other),
            };
            let mut preview_style = value.clone().unwrap_or_default();
            preview_style.effect = (option != "none").then(|| option.to_owned());
            let click_value = value.clone();
            let click_change = on_change.clone();
            div()
                .id(SharedString::from(format!("{id}-effect-{option}")))
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.0))
                .py(theme_spacing(2.0))
                .px(theme_spacing(1.0))
                .rounded(px(EFFECT_RADIUS))
                .cursor_pointer()
                .border(px(if selected { 2.0 } else { 1.0 }))
                .border_color(if selected { primary } else { neutral })
                .on_click(move |_event, _window, cx| {
                    update_style(&click_value, &click_change, cx, |style| {
                        style.effect = (option != "none").then(|| option.to_owned())
                    });
                })
                .child(NamePreview {
                    text: "Aa".into(),
                    style: Some(preview_style),
                    font_size: Some(px(EFFECT_PREVIEW_SIZE)),
                    level: None,
                    bold: true,
                    font_family: name_font.clone(),
                    opened_at,
                })
                .child(div().typography(TypographyLevel::BodyXs).child(t(label)))
                .into_any_element()
        })
        .collect();
    let mut buttons = effect_buttons.into_iter().peekable();
    let mut effect_rows = Vec::new();
    while buttons.peek().is_some() {
        let row: Vec<AnyElement> = buttons.by_ref().take(EFFECT_COLUMNS).collect();
        let filler = EFFECT_COLUMNS - row.len();
        effect_rows.push(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(EFFECT_GAP))
                .children(
                    row.into_iter()
                        .map(|button| div().flex_1().min_w_0().child(button)),
                )
                .children((0..filler).map(|_| div().flex_1())),
        );
    }
    let reset_effect_value = value.clone();
    let reset_effect_change = on_change.clone();
    let on_reset_effect: Option<InspectorAction> = effect.is_some().then(|| {
        Rc::new(move |_window: &mut Window, cx: &mut App| {
            update_style(&reset_effect_value, &reset_effect_change, cx, |style| {
                style.effect = None
            })
        }) as InspectorAction
    });
    let font_value = value.clone();
    let font_change = on_change.clone();

    div()
        .relative()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .when(disabled, |panel| panel.opacity(DISABLED_OPACITY))
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    ..paper::default_props()
                },
                cx,
            )
            .items_center()
            .justify_center()
            .p(theme_spacing(1.5))
            .rounded(px(PREVIEW_RADIUS))
            .child(NamePreview {
                text: display_name.into(),
                style: value.clone(),
                font_size: None,
                level: Some(TypographyLevel::TitleMd),
                bold: false,
                font_family: name_font.clone(),
                opened_at,
            }),
        )
        .when(show_font, |panel| {
            panel.child(CompactFontPicker {
                id: SharedString::from(format!("{id}-font")),
                label: t("settings:profile.inspector.appearance.nameFont").into(),
                description: Some(
                    t("settings:profile.inspector.appearance.nameFontDescription").into(),
                ),
                owner_id: owner_id.clone(),
                value: value.as_ref().and_then(|style| style.font.clone()),
                allow_clear: true,
                rest,
                on_change: Rc::new(move |font, _window, cx| {
                    update_style(&font_value, &font_change, cx, |style| style.font = font);
                }),
            })
        })
        .child(color_field(
            ColorFieldProps {
                id: SharedString::from(format!("{id}-color")),
                label: &t("settings:profile.inspector.appearance.nameColor"),
                hint: &t("settings:profile.inspector.appearance.nameColorDescription"),
                current: value.as_ref().and_then(|style| style.color.clone()),
                allow_gradient: true,
                apply: |style, color| style.color = color,
            },
            &value,
            &on_change,
            cx,
        ))
        .child(profile_inspector_field(
            InspectorField::new(
                SharedString::from(format!("{id}-effect")),
                t("settings:profile.inspector.appearance.nameEffect"),
            )
            .on_reset(on_reset_effect),
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(EFFECT_GAP))
                    .children(effect_rows)
                    .into_any_element(),
            ),
            cx,
        ))
        .when(show_effect_color, |panel| {
            panel.child(color_field(
                ColorFieldProps {
                    id: SharedString::from(format!("{id}-effect-color")),
                    label: &t("settings:profile.inspector.appearance.effectColor"),
                    hint: &t("settings:profile.inspector.appearance.effectColorDescription"),
                    current: value.as_ref().and_then(|style| style.effect_color.clone()),
                    allow_gradient: false,
                    apply: |style, color| style.effect_color = color,
                },
                &value,
                &on_change,
                cx,
            ))
        })
        .when(disabled, |panel| {
            panel.child(
                div()
                    .id(SharedString::from(format!("{id}-disabled")))
                    .absolute()
                    .inset_0()
                    .occlude(),
            )
        })
        .into_any_element()
}
