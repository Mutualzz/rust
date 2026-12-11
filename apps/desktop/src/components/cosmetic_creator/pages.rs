use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, Context, SharedString, Window, div, prelude::*};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::cosmetics::creator::{
    CosmeticCreatorPage as CreatorPage, EquippedState, cosmetic_templates, create_default_spec,
    equipped_state,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{
    COSMETIC_LIBRARY_PAGE_SIZE, CosmeticEquipValue, CosmeticLibraryPage, CosmeticLibrarySort,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    ApiCosmetic, CosmeticKind, CosmeticSpec, CosmeticStatus, CosmeticVisibility, User,
};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, InputProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::CosmeticCreatorPage;
use super::cosmetic_creator_actions::{
    PendingDiscard, delete_task, equip, equip_from_library, set_published, set_saved,
};
use super::cosmetic_row::{CosmeticRow, cosmetic_row};
use crate::components::button;
use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::font_picker::custom_font_row::{CustomFontRowAction, FontRowHandler};
use crate::components::font_picker::font_modals;
use crate::components::list_section::list_section_header;
use crate::components::modals::delete_confirm::{DeleteRequest, confirm_delete};
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, profile_inspector_field,
};
use crate::components::user_settings::settings_field::settings_toggle_row;
use crate::stores::{cosmetic_creator_store, query_client};

const NAME_MAX_LENGTH: usize = 32;
const DESCRIPTION_MAX_LENGTH: usize = 500;
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(400);
const LIBRARY_STALE_TIME: Duration = Duration::from_secs(60);
const LIBRARY_SORTS: [CosmeticLibrarySort; 2] =
    [CosmeticLibrarySort::Popular, CosmeticLibrarySort::New];
const SECTION_MINE: &str = "mine";
const SECTION_SAVED: &str = "saved";

fn kind_text(kind: CosmeticKind, key: &str) -> String {
    t(&format!(
        "settings:cosmeticCreator.kindText.{}.{key}",
        kind.value()
    ))
}

fn author_name(cosmetic: &ApiCosmetic) -> Option<String> {
    cosmetic.author.as_ref().map(|author| {
        author
            .global_name
            .clone()
            .unwrap_or_else(|| author.username.clone())
    })
}

fn page_stack(gap: f32, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(gap))
        .children(children)
        .into_any_element()
}

fn section_label(text: String, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::LabelXs)
        .text_color(cx.theme().typography.colors.muted)
        .child(text)
        .into_any_element()
}

fn muted_text(text: String, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.muted)
        .child(text)
        .into_any_element()
}

fn error_line(error: Option<&str>, cx: &App) -> Option<AnyElement> {
    let danger = cx.theme().colors.danger;
    error.map(|error| {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(danger)
            .child(error.to_owned())
            .into_any_element()
    })
}

fn action(
    key: &'static str,
    label: String,
    icon: IconName,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> CustomFontRowAction {
    CustomFontRowAction {
        key,
        label: label.into(),
        icon,
        icon_weight: Weight::Regular,
        danger: false,
        disabled: false,
        always_visible: false,
        on_click: Rc::new(on_click),
    }
}

fn library_key(
    kind: CosmeticKind,
    query: &str,
    sort: CosmeticLibrarySort,
    page: usize,
) -> QueryKey {
    QueryKey::new([
        "cosmetics".to_owned(),
        "library".to_owned(),
        kind.value().to_owned(),
        query.to_owned(),
        sort.value().to_owned(),
        page.to_string(),
    ])
}

struct LibraryPages {
    cosmetics: Vec<ApiCosmetic>,
    is_loading: bool,
    has_next_page: bool,
    is_fetching_next_page: bool,
}

impl CosmeticCreatorPage {
    fn account_user(&self, cx: &App) -> Option<User> {
        self.client_state.read(cx).current_user.clone()
    }

    fn equipped(&self, kind: CosmeticKind, cx: &App) -> EquippedState {
        let client_state = self.client_state.read(cx);
        let user = client_state.current_user.as_ref();
        let member = cosmetic_creator_store::read(cx)
            .space_id
            .as_deref()
            .zip(user)
            .and_then(|(space_id, user)| client_state.known_member_cosmetics(space_id, &user.id));
        equipped_state(
            kind,
            user.and_then(|user| user.equipped_cosmetics.as_ref()),
            member,
        )
    }

    fn guard_handler(&self, action: PendingDiscard, cx: &mut Context<Self>) -> FontRowHandler {
        let page = cx.weak_entity();
        Rc::new(move |_window, cx| {
            let action = action.clone();
            let _ = page.update(cx, |page, cx| page.guard(action, cx));
        })
    }

    fn equip_handler(
        &self,
        kind: CosmeticKind,
        value: CosmeticEquipValue,
        space_id: Option<String>,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let rest = self.rest.clone();
        move |_window, cx| equip(&rest, kind, value.clone(), space_id.clone(), cx)
    }

    fn row(&self, row: CosmeticRow, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let account_user = self.account_user(cx);
        cosmetic_row(row, account_user.as_ref(), &self.rest, window, cx)
    }

    pub(super) fn details_page(&self, cx: &App) -> AnyElement {
        let state = cosmetic_creator_store::read(cx);
        let text_field = |id: &'static str,
                          field: &str,
                          max_length: usize,
                          value: String,
                          apply: fn(
            String,
        )
            -> mutualzz_client::cosmetics::creator::DraftChanges| {
            let input = ControlledInput::new(
                id,
                ControlledInputKind::Single(InputProps {
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    ..InputProps::default()
                }),
            )
            .max_length(max_length)
            .value(value)
            .on_change(move |text, _window, cx| {
                let text = text.to_string();
                cosmetic_creator_store::update(cx, |state| state.set_values(apply(text)));
            });
            profile_inspector_field(
                InspectorField::new(id, t(&format!("settings:cosmeticCreator.details.{field}")))
                    .hint(t(&format!("settings:cosmeticCreator.details.{field}Hint"))),
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .child(input)
                        .children(error_line(state.error(field), cx))
                        .into_any_element(),
                ),
                cx,
            )
        };
        let mut children = vec![
            text_field(
                "cosmetic-creator-name",
                "name",
                NAME_MAX_LENGTH,
                state.values.name.clone(),
                |name| mutualzz_client::cosmetics::creator::DraftChanges {
                    name: Some(name),
                    ..Default::default()
                },
            ),
            text_field(
                "cosmetic-creator-description",
                "description",
                DESCRIPTION_MAX_LENGTH,
                state.values.description.clone(),
                |description| mutualzz_client::cosmetics::creator::DraftChanges {
                    description: Some(description),
                    ..Default::default()
                },
            ),
        ];
        if state.values.kind == CosmeticKind::ProfileEffect {
            children.push(
                settings_toggle_row(
                    "cosmetic-show-on-profile-page",
                    &t("settings:cosmeticCreator.details.showOnProfilePage"),
                    Some(&t("settings:cosmeticCreator.details.showOnProfilePageHint")),
                    state.values.spec.shows_on_profile_page(),
                    |checked, _, cx| {
                        cosmetic_creator_store::update(cx, |state| {
                            state.set_show_on_profile_page(checked)
                        })
                    },
                    cx,
                )
                .into_any_element(),
            );
        }
        page_stack(3.0, children)
    }

    pub(super) fn new_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let kind = cosmetic_creator_store::read(cx).values.kind;
        let blank = CosmeticRow {
            id: "cosmetic-creator-new-blank".into(),
            kind,
            name: t("settings:cosmeticCreator.templates.blank").into(),
            detail: Some(kind_text(kind, "blankDetail").into()),
            spec: create_default_spec(kind),
            selected: false,
            disabled: false,
            actions: Vec::new(),
            on_select: Some(self.guard_handler(PendingDiscard::StartNew(kind, None), cx)),
        };
        let blank = self.row(blank, window, cx);
        let templates = cosmetic_templates(kind);
        let mut children = vec![page_stack(
            1.0,
            vec![muted_text(kind_text(kind, "newHint"), cx), blank],
        )];
        if !templates.is_empty() {
            let mut rows = vec![section_label(
                t("settings:cosmeticCreator.templates.pride"),
                cx,
            )];
            for template in templates {
                let name = t(&format!(
                    "settings:cosmeticCreator.templates.{}",
                    template.key
                ));
                let on_select = self.guard_handler(
                    PendingDiscard::StartNew(kind, Some((name.clone(), template.spec.clone()))),
                    cx,
                );
                rows.push(self.row(
                    CosmeticRow {
                        id: SharedString::from(format!(
                            "cosmetic-creator-template-{}",
                            template.key
                        )),
                        kind,
                        name: name.into(),
                        detail: None,
                        spec: template.spec,
                        selected: false,
                        disabled: false,
                        actions: Vec::new(),
                        on_select: Some(on_select),
                    },
                    window,
                    cx,
                ));
            }
            children.push(page_stack(1.0, rows));
        }
        page_stack(3.0, children)
    }

    fn equip_action(
        &self,
        cosmetic: &ApiCosmetic,
        equipped: &EquippedState,
        unequip_value: &CosmeticEquipValue,
        space_id: &Option<String>,
    ) -> CustomFontRowAction {
        let is_equipped = equipped.effective_id.as_deref() == Some(cosmetic.id.as_str());
        let value = if is_equipped {
            unequip_value.clone()
        } else {
            CosmeticEquipValue::Cosmetic(cosmetic.id.clone())
        };
        CustomFontRowAction {
            disabled: cosmetic.status == CosmeticStatus::Removed,
            ..action(
                "equip",
                if is_equipped {
                    t("settings:cosmeticCreator.actions.unequip")
                } else {
                    t("settings:cosmeticCreator.actions.equip")
                },
                if is_equipped {
                    IconName::XCircle
                } else {
                    IconName::CheckCircle
                },
                self.equip_handler(cosmetic.kind, value, space_id.clone()),
            )
        }
    }

    pub(super) fn yours_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = cosmetic_creator_store::read(cx);
        let kind = state.values.kind;
        let space_id = state.space_id.clone();
        let loaded_id = state.values.id.clone();
        let equipped = self.equipped(kind, cx);
        let account_id = self.account_user(cx).map(|user| user.id);
        let mine = super::my_cosmetics(cx);
        let own_cosmetics: Vec<ApiCosmetic> = mine
            .map(|mine| {
                mine.cosmetics
                    .iter()
                    .filter(|cosmetic| cosmetic.kind == kind)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let saved_cosmetics: Vec<ApiCosmetic> = mine
            .map(|mine| {
                mine.saved
                    .iter()
                    .filter(|cosmetic| cosmetic.kind == kind)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let wearing = own_cosmetics
            .iter()
            .chain(saved_cosmetics.iter())
            .find(|cosmetic| Some(cosmetic.id.as_str()) == equipped.effective_id.as_deref())
            .cloned();
        let space_name = space_id.as_ref().and_then(|space_id| {
            self.client_state
                .read(cx)
                .spaces
                .iter()
                .find(|space| &space.id == space_id)
                .map(|space| space.name.clone())
        });
        let unequip_value = if space_id.is_some() {
            CosmeticEquipValue::Main
        } else {
            CosmeticEquipValue::None
        };

        let mut wearing_actions = Vec::new();
        if space_id.is_some() {
            if !equipped.using_main {
                wearing_actions.push(CustomFontRowAction {
                    always_visible: true,
                    ..action(
                        "useMain",
                        t("settings:cosmeticCreator.actions.useMain"),
                        IconName::UserCircle,
                        self.equip_handler(kind, CosmeticEquipValue::Main, space_id.clone()),
                    )
                });
            }
            if !equipped.none_here {
                wearing_actions.push(CustomFontRowAction {
                    always_visible: true,
                    ..action(
                        "noneHere",
                        t("settings:cosmeticCreator.actions.noneHere"),
                        IconName::Prohibit,
                        self.equip_handler(kind, CosmeticEquipValue::None, space_id.clone()),
                    )
                });
            }
        } else if equipped.effective_id.is_some() {
            wearing_actions.push(CustomFontRowAction {
                always_visible: true,
                ..action(
                    "unequip",
                    t("settings:cosmeticCreator.actions.unequip"),
                    IconName::XCircle,
                    self.equip_handler(kind, CosmeticEquipValue::None, None),
                )
            });
        }
        let wearing_name = match &wearing {
            Some(cosmetic) => cosmetic.name.clone(),
            None if equipped.none_here => kind_text(kind, "noneHere"),
            None => t("settings:cosmeticCreator.yours.nothing"),
        };
        let wearing_detail = wearing.as_ref().and_then(|cosmetic| {
            if Some(&cosmetic.author_id) == account_id.as_ref() {
                Some(t("settings:cosmeticCreator.library.yours"))
            } else {
                author_name(cosmetic)
            }
        });
        let wearing_select = wearing
            .as_ref()
            .filter(|cosmetic| Some(&cosmetic.author_id) == account_id.as_ref())
            .map(|cosmetic| {
                self.guard_handler(PendingDiscard::Load(Box::new(cosmetic.clone())), cx)
            });
        let wearing_row = self.row(
            CosmeticRow {
                id: "cosmetic-creator-wearing".into(),
                kind,
                name: wearing_name.into(),
                detail: wearing_detail.map(Into::into),
                spec: wearing
                    .as_ref()
                    .map(|cosmetic| cosmetic.spec.clone())
                    .unwrap_or_else(CosmeticSpec::default),
                selected: false,
                disabled: false,
                actions: wearing_actions,
                on_select: wearing_select,
            },
            window,
            cx,
        );
        let wearing_label = match &space_name {
            Some(space) => t_args(
                "settings:cosmeticCreator.yours.wearingSpace",
                &[("space", space)],
            ),
            None => t("settings:cosmeticCreator.yours.wearingMain"),
        };
        let mut children = vec![page_stack(
            1.0,
            vec![section_label(wearing_label, cx), wearing_row],
        )];

        let mine_open = !self.closed_sections.contains(SECTION_MINE);
        let mut mine_children =
            vec![self.section_header(SECTION_MINE, kind_text(kind, "mine"), mine_open, cx)];
        if mine_open {
            if own_cosmetics.is_empty() {
                mine_children.push(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(theme_spacing(1.0))
                        .child(muted_text(kind_text(kind, "empty"), cx))
                        .child(
                            Button::new(
                                "cosmetic-creator-yours-new",
                                kind_text(kind, "new"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    color: Color::Primary.into(),
                                    ..button::default_props()
                                },
                            )
                            .on_click(|_event, _window, cx| {
                                cosmetic_creator_store::update(cx, |state| {
                                    state.toggle_page(CreatorPage::New)
                                });
                            }),
                        )
                        .into_any_element(),
                );
            }
            for cosmetic in &own_cosmetics {
                let is_public = cosmetic.visibility == CosmeticVisibility::Public;
                let removed = cosmetic.status == CosmeticStatus::Removed;
                let visibility = if removed {
                    t("settings:cosmeticCreator.yours.removed")
                } else if is_public {
                    t("settings:cosmeticCreator.yours.public")
                } else {
                    t("settings:cosmeticCreator.yours.private")
                };
                let is_equipped = equipped.effective_id.as_deref() == Some(cosmetic.id.as_str());
                let detail = if is_equipped {
                    format!(
                        "{} · {visibility}",
                        t("settings:cosmeticCreator.yours.equipped")
                    )
                } else {
                    visibility
                };
                let publish_rest = self.rest.clone();
                let publish_id = cosmetic.id.clone();
                let delete_rest = self.rest.clone();
                let delete_id = cosmetic.id.clone();
                let delete_name = cosmetic.name.clone();
                let actions = vec![
                    self.equip_action(cosmetic, &equipped, &unequip_value, &space_id),
                    CustomFontRowAction {
                        disabled: removed,
                        ..action(
                            "publish",
                            if is_public {
                                t("settings:cosmeticCreator.actions.unpublish")
                            } else {
                                t("settings:cosmeticCreator.actions.publish")
                            },
                            if is_public {
                                IconName::GlobeX
                            } else {
                                IconName::Globe
                            },
                            move |_window, cx| {
                                set_published(&publish_rest, publish_id.clone(), !is_public, cx)
                            },
                        )
                    },
                    CustomFontRowAction {
                        danger: true,
                        ..action(
                            "delete",
                            t("settings:cosmeticCreator.actions.delete"),
                            IconName::Trash,
                            move |window, cx| {
                                let rest = delete_rest.clone();
                                let cosmetic_id = delete_id.clone();
                                confirm_delete(
                                    DeleteRequest {
                                        modal_id: format!("cosmetic-delete-{cosmetic_id}"),
                                        title: t("settings:cosmeticCreator.delete.title").into(),
                                        description: t_args(
                                            "settings:cosmeticCreator.delete.description",
                                            &[("name", &delete_name)],
                                        )
                                        .into(),
                                        on_confirm: Rc::new(move |_window, cx| {
                                            delete_task(&rest, cosmetic_id.clone(), cx)
                                        }),
                                    },
                                    window,
                                    cx,
                                );
                            },
                        )
                    },
                ];
                let on_select =
                    self.guard_handler(PendingDiscard::Load(Box::new(cosmetic.clone())), cx);
                mine_children.push(self.row(
                    CosmeticRow {
                        id: SharedString::from(format!("cosmetic-creator-mine-{}", cosmetic.id)),
                        kind,
                        name: cosmetic.name.clone().into(),
                        detail: Some(detail.into()),
                        spec: cosmetic.spec.clone(),
                        selected: loaded_id.as_deref() == Some(cosmetic.id.as_str()),
                        disabled: false,
                        actions,
                        on_select: Some(on_select),
                    },
                    window,
                    cx,
                ));
            }
        }
        children.push(page_stack(1.0, mine_children));

        if !saved_cosmetics.is_empty() {
            let saved_open = !self.closed_sections.contains(SECTION_SAVED);
            let mut saved_children =
                vec![self.section_header(SECTION_SAVED, kind_text(kind, "saved"), saved_open, cx)];
            if saved_open {
                for cosmetic in &saved_cosmetics {
                    let is_equipped =
                        equipped.effective_id.as_deref() == Some(cosmetic.id.as_str());
                    let author = author_name(cosmetic);
                    let detail = if !is_equipped {
                        author
                    } else {
                        let equipped_label = t("settings:cosmeticCreator.yours.equipped");
                        Some(match author {
                            Some(author) => format!("{equipped_label} · {author}"),
                            None => equipped_label,
                        })
                    };
                    let unsave_rest = self.rest.clone();
                    let unsave_id = cosmetic.id.clone();
                    let actions = vec![
                        self.equip_action(cosmetic, &equipped, &unequip_value, &space_id),
                        CustomFontRowAction {
                            icon_weight: Weight::Fill,
                            ..action(
                                "unsave",
                                t("settings:cosmeticCreator.actions.unsave"),
                                IconName::BookmarkSimple,
                                move |_window, cx| {
                                    set_saved(&unsave_rest, unsave_id.clone(), false, cx)
                                },
                            )
                        },
                    ];
                    let select_value = if is_equipped {
                        unequip_value.clone()
                    } else {
                        CosmeticEquipValue::Cosmetic(cosmetic.id.clone())
                    };
                    let on_select: FontRowHandler =
                        Rc::new(self.equip_handler(kind, select_value, space_id.clone()));
                    saved_children.push(self.row(
                        CosmeticRow {
                            id: SharedString::from(format!(
                                "cosmetic-creator-saved-{}",
                                cosmetic.id
                            )),
                            kind,
                            name: cosmetic.name.clone().into(),
                            detail: detail.map(Into::into),
                            spec: cosmetic.spec.clone(),
                            selected: false,
                            disabled: false,
                            actions,
                            on_select: Some(on_select),
                        },
                        window,
                        cx,
                    ));
                }
            }
            children.push(page_stack(1.0, saved_children));
        }
        page_stack(3.0, children)
    }

    fn section_header(
        &self,
        section: &'static str,
        name: String,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = cx.weak_entity();
        list_section_header(
            format!("cosmetic-creator-section-{section}"),
            name,
            open,
            move |_window, cx| {
                let _ = page.update(cx, |page, cx| {
                    if !page.closed_sections.remove(section) {
                        page.closed_sections.insert(section);
                    }
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }

    fn sync_library_search(&mut self, cx: &mut Context<Self>) {
        let query = self.library_search.trim().to_owned();
        self.library_debounce = cx.spawn(async move |page, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let _ = page.update(cx, |page, cx| {
                if page.library_query != query {
                    page.library_query = query;
                    page.library_page_count = 1;
                    cx.notify();
                }
            });
        });
    }

    fn ensure_library(&self, kind: CosmeticKind, cx: &mut App) {
        for page in 0..self.library_page_count.max(1) {
            let rest = self.rest.clone();
            let query = self.library_query.clone();
            let sort = self.library_sort;
            query_client::ensure(
                &library_key(kind, &query, sort, page),
                QueryOptions::stale_after(LIBRARY_STALE_TIME),
                move || {
                    let rest = rest.clone();
                    let query = query.clone();
                    async move {
                        rest.cosmetic_library(kind, &query, sort, page * COSMETIC_LIBRARY_PAGE_SIZE)
                            .await
                    }
                },
                cx,
            );
        }
    }

    fn library_pages(&self, kind: CosmeticKind, cx: &App) -> LibraryPages {
        let mut cosmetics = Vec::new();
        let mut has_next_page = false;
        let mut is_fetching_next_page = false;
        let mut is_loading = false;
        for page in 0..self.library_page_count.max(1) {
            let key = library_key(kind, &self.library_query, self.library_sort, page);
            match query_client::data::<CosmeticLibraryPage>(&key, cx) {
                Some(data) => {
                    cosmetics.extend(data.cosmetics.iter().cloned());
                    has_next_page = data.has_more;
                }
                None => {
                    let fetching = query_client::state(&key, cx).is_fetching;
                    is_loading = page == 0 && fetching;
                    is_fetching_next_page = page > 0 && fetching;
                    has_next_page = is_fetching_next_page;
                    break;
                }
            }
        }
        LibraryPages {
            cosmetics,
            is_loading,
            has_next_page,
            is_fetching_next_page,
        }
    }

    pub(super) fn library_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = cosmetic_creator_store::read(cx);
        let kind = state.values.kind;
        let space_id = state.space_id.clone();
        let preview_id = state
            .library_preview
            .as_ref()
            .map(|cosmetic| cosmetic.id.clone());
        self.ensure_library(kind, cx);
        let library = self.library_pages(kind, cx);
        let equipped = self.equipped(kind, cx);
        let account_id = self.account_user(cx).map(|user| user.id);
        let saved_ids: Vec<String> = super::my_cosmetics(cx)
            .map(|mine| {
                mine.saved
                    .iter()
                    .map(|cosmetic| cosmetic.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let unequip_value = if space_id.is_some() {
            CosmeticEquipValue::Main
        } else {
            CosmeticEquipValue::None
        };

        let search_page = cx.weak_entity();
        let search = ControlledInput::new(
            "cosmetic-creator-library-search",
            ControlledInputKind::Single(InputProps {
                size: SizeValue::Size(Size::Sm),
                full_width: true,
                ..InputProps::default()
            }),
        )
        .value(self.library_search.clone())
        .placeholder(kind_text(kind, "search"))
        .on_change(move |text, _window, cx| {
            let _ = search_page.update(cx, |page, cx| {
                page.library_search = text.to_string();
                page.sync_library_search(cx);
                cx.notify();
            });
        })
        .into_any_element();
        let sort_buttons: Vec<AnyElement> = LIBRARY_SORTS
            .iter()
            .copied()
            .map(|option| {
                let page = cx.weak_entity();
                Button::new(
                    SharedString::from(format!("cosmetic-creator-library-sort-{}", option.value())),
                    t(&format!("settings:themeCreator.library.{}", option.value())),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: if option == self.library_sort {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    let _ = page.update(cx, |page, cx| {
                        if page.library_sort != option {
                            page.library_sort = option;
                            page.library_page_count = 1;
                            cx.notify();
                        }
                    });
                })
                .into_any_element()
            })
            .collect();

        let mut rows = Vec::new();
        for cosmetic in &library.cosmetics {
            let own = Some(&cosmetic.author_id) == account_id.as_ref();
            let is_equipped = equipped.effective_id.as_deref() == Some(cosmetic.id.as_str());
            let is_saved = saved_ids.contains(&cosmetic.id);
            let remix_page = cx.weak_entity();
            let remix_id = cosmetic.id.clone();
            let remix = action(
                "remix",
                t("settings:cosmeticCreator.actions.remix"),
                IconName::Copy,
                move |_window, cx| {
                    let action = PendingDiscard::Remix(remix_id.clone());
                    let _ = remix_page.update(cx, |page, cx| page.guard(action, cx));
                },
            );
            let actions = if own {
                vec![remix]
            } else {
                let use_rest = self.rest.clone();
                let use_cosmetic = cosmetic.clone();
                let use_space_id = space_id.clone();
                let use_unequip = unequip_value.clone();
                let save_rest = self.rest.clone();
                let save_id = cosmetic.id.clone();
                let report_rest = self.rest.clone();
                let report_id = cosmetic.id.clone();
                let report_name = cosmetic.name.clone();
                vec![
                    action(
                        "use",
                        if is_equipped {
                            t("settings:cosmeticCreator.actions.unequip")
                        } else {
                            t("settings:cosmeticCreator.actions.use")
                        },
                        if is_equipped {
                            IconName::XCircle
                        } else {
                            IconName::CheckCircle
                        },
                        move |_window, cx| {
                            if is_equipped {
                                equip(
                                    &use_rest,
                                    use_cosmetic.kind,
                                    use_unequip.clone(),
                                    use_space_id.clone(),
                                    cx,
                                );
                            } else {
                                equip_from_library(
                                    &use_rest,
                                    &use_cosmetic,
                                    is_saved,
                                    use_space_id.clone(),
                                    cx,
                                );
                            }
                        },
                    ),
                    CustomFontRowAction {
                        icon_weight: if is_saved {
                            Weight::Fill
                        } else {
                            Weight::Regular
                        },
                        always_visible: is_saved,
                        ..action(
                            "save",
                            if is_saved {
                                t("settings:cosmeticCreator.actions.unsave")
                            } else {
                                kind_text(kind, "save")
                            },
                            IconName::BookmarkSimple,
                            move |_window, cx| {
                                set_saved(&save_rest, save_id.clone(), !is_saved, cx)
                            },
                        )
                    },
                    remix,
                    CustomFontRowAction {
                        icon_weight: Weight::Fill,
                        ..action(
                            "report",
                            t("common:report.action"),
                            IconName::Flag,
                            move |_window, cx| {
                                font_modals::open_report(
                                    "cosmetic",
                                    report_id.clone(),
                                    report_name.clone(),
                                    report_rest.clone(),
                                    cx,
                                )
                            },
                        )
                    },
                ]
            };
            let mut detail_parts = vec![if own {
                Some(t("settings:cosmeticCreator.library.yours"))
            } else {
                author_name(cosmetic)
            }];
            if is_equipped {
                detail_parts.push(Some(t("settings:cosmeticCreator.yours.equipped")));
            }
            detail_parts.push(Some(t_args(
                "settings:fonts.uses",
                &[("count", &cosmetic.use_count.to_string())],
            )));
            let detail = detail_parts
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            let selected = preview_id.as_deref() == Some(cosmetic.id.as_str());
            let preview_cosmetic = cosmetic.clone();
            let on_select: FontRowHandler = Rc::new(move |_window, cx| {
                let next = (!selected).then(|| preview_cosmetic.clone());
                cosmetic_creator_store::update(cx, |state| state.preview_library_cosmetic(next));
            });
            rows.push(self.row(
                CosmeticRow {
                    id: SharedString::from(format!("cosmetic-creator-library-{}", cosmetic.id)),
                    kind: cosmetic.kind,
                    name: cosmetic.name.clone().into(),
                    detail: Some(detail.into()),
                    spec: cosmetic.spec.clone(),
                    selected,
                    disabled: false,
                    actions,
                    on_select: Some(on_select),
                },
                window,
                cx,
            ));
        }
        if !library.is_loading && library.cosmetics.is_empty() {
            rows.push(muted_text(kind_text(kind, "libraryEmpty"), cx));
        }
        let load_more = library.has_next_page.then(|| {
            let page = cx.weak_entity();
            Button::new(
                "cosmetic-creator-library-load-more",
                t("settings:themeCreator.library.loadMore"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    loading: library.is_fetching_next_page,
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = page.update(cx, |page, cx| {
                    page.library_page_count += 1;
                    cx.notify();
                });
            })
            .into_any_element()
        });
        let mut children = vec![
            search,
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(0.5))
                .children(sort_buttons)
                .into_any_element(),
            page_stack(1.0, rows),
        ];
        children.extend(load_more);
        page_stack(2.0, children)
    }
}
