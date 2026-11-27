mod bans;
mod expressions;
mod invites;
pub mod minecraft_bridge;
mod profile;
pub mod role_add_members;
mod role_edit;
mod roles;
mod theme;

use mutualzz_i18n::t;
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, Pixels, Point, ScrollHandle,
    SharedString, Subscription, Task, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::permissions::{
    PERMISSION_BAN_MEMBERS, PERMISSION_CREATE_EXPRESSIONS, PERMISSION_MANAGE_EXPRESSIONS,
    PERMISSION_MANAGE_ROLES, PERMISSION_MANAGE_SPACE, has_any_permission,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::{Space, SpaceBan};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, IconButton, IconButtonProps,
    InputState, InputStateEvent, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyColor, TypographyLevel,
    Variant, theme_spacing,
};

use crate::components::icon_button;
use crate::components::image_cropper::ImageCropperState;
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::components::user_settings::pages::user::expressions::user_expressions_settings::ExpressionsPageState;

const MODAL_WIDTH_FRACTION: f32 = 0.6;
const MODAL_HEIGHT_FRACTION: f32 = 0.75;
const MODAL_RADIUS: f32 = 24.0;
pub(super) const SIDEBAR_WIDTH: f32 = 175.0;
const SPACE_NAME_MAX_WIDTH: f32 = 150.0;
const HEADER_CLOSE_MARGIN: f32 = 8.0;
const SIDEBAR_BUTTON_PADDING: f32 = 5.0;
const SIDEBAR_BUTTON_GAP: f32 = 5.0;
const CATEGORY_DIVIDER_OPACITY: f32 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpaceSettingsPage {
    Profile,
    Theme,
    MinecraftBridge,
    Roles,
    Invites,
    Expressions,
    Bans,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpaceSettingsCategory {
    General,
    Integrations,
    People,
    Moderation,
}

impl SpaceSettingsPage {
    pub fn title(self) -> String {
        match self {
            SpaceSettingsPage::Profile => t("space:nav.pages.profile"),
            SpaceSettingsPage::Theme => t("space:nav.pages.theme"),
            SpaceSettingsPage::MinecraftBridge => t("space:nav.pages.minecraftBridge"),
            SpaceSettingsPage::Roles => t("space:nav.pages.roles"),
            SpaceSettingsPage::Invites => t("space:nav.pages.invites"),
            SpaceSettingsPage::Expressions => t("space:nav.pages.expressions"),
            SpaceSettingsPage::Bans => t("space:nav.pages.bans"),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            SpaceSettingsPage::Profile => IconName::PaintBrush,
            SpaceSettingsPage::Theme => IconName::Palette,
            SpaceSettingsPage::MinecraftBridge => IconName::Cube,
            SpaceSettingsPage::Roles => IconName::TreeStructure,
            SpaceSettingsPage::Invites => IconName::PaperPlaneTilt,
            SpaceSettingsPage::Expressions => IconName::Smiley,
            SpaceSettingsPage::Bans => IconName::Gavel,
        }
    }

    fn permissions(self) -> &'static [u64] {
        match self {
            SpaceSettingsPage::Profile
            | SpaceSettingsPage::Theme
            | SpaceSettingsPage::MinecraftBridge
            | SpaceSettingsPage::Invites => &[PERMISSION_MANAGE_SPACE],
            SpaceSettingsPage::Roles => &[PERMISSION_MANAGE_ROLES],
            SpaceSettingsPage::Expressions => {
                &[PERMISSION_MANAGE_EXPRESSIONS, PERMISSION_CREATE_EXPRESSIONS]
            }
            SpaceSettingsPage::Bans => &[PERMISSION_BAN_MEMBERS],
        }
    }

    pub fn visible(self, bits: u64) -> bool {
        has_any_permission(bits, self.permissions())
    }
}

impl SpaceSettingsCategory {
    pub const ALL: [SpaceSettingsCategory; 4] = [
        SpaceSettingsCategory::General,
        SpaceSettingsCategory::Integrations,
        SpaceSettingsCategory::People,
        SpaceSettingsCategory::Moderation,
    ];

    pub fn title(self) -> String {
        match self {
            SpaceSettingsCategory::General => t("space:nav.categories.general"),
            SpaceSettingsCategory::Integrations => t("space:nav.categories.integrations"),
            SpaceSettingsCategory::People => t("space:nav.categories.people"),
            SpaceSettingsCategory::Moderation => t("space:nav.categories.moderation"),
        }
    }

    pub fn pages(self) -> &'static [SpaceSettingsPage] {
        match self {
            SpaceSettingsCategory::General => {
                &[SpaceSettingsPage::Profile, SpaceSettingsPage::Theme]
            }
            SpaceSettingsCategory::Integrations => &[SpaceSettingsPage::MinecraftBridge],
            SpaceSettingsCategory::People => &[
                SpaceSettingsPage::Roles,
                SpaceSettingsPage::Invites,
                SpaceSettingsPage::Expressions,
            ],
            SpaceSettingsCategory::Moderation => &[SpaceSettingsPage::Bans],
        }
    }

    pub fn visible(self, bits: u64) -> bool {
        self.pages().iter().any(|page| page.visible(bits))
    }
}

pub enum SpaceSettingsEvent {
    Close,
    CreateTheme,
    DeleteSpace,
    Unban(Box<SpaceBan>),
    DeleteRole {
        role_id: String,
        role_name: String,
    },
    RoleMenu {
        role_id: String,
        position: Point<Pixels>,
    },
    AddRoleMembers {
        role_id: String,
    },
    EditExpression(Box<crate::components::expression::expression_editor::PendingExpression>),
}

pub struct SpaceSettingsModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    page: SpaceSettingsPage,
    name: Entity<InputState>,
    description: Entity<InputState>,
    description_emojis: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    description_toolbar: Entity<crate::components::markdown::hover_toolbar::HoverToolbar>,
    cropper: Entity<ImageCropperState>,
    remove_icon: bool,
    profile_error: Option<String>,
    saving_profile: bool,
    copied_invite: Option<String>,
    hovered_invite: Option<String>,
    deleting_all_invites: bool,
    ban_search: Entity<InputState>,
    hovered_ban: Option<String>,
    bans_requested: bool,
    role_search: Entity<InputState>,
    current_role: Option<String>,
    role_tab: roles::RoleTab,
    role_draft: Option<mutualzz_client::roles::RoleDraft>,
    role_base: Option<mutualzz_client::roles::RoleDraft>,
    role_name: Entity<InputState>,
    role_permission_search: Entity<InputState>,
    role_member_search: Entity<InputState>,
    role_scroll: ScrollHandle,
    role_group_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    role_group_jump: Option<gpui::Task<()>>,
    creating_role: bool,
    updating_role: bool,
    reordering_roles: bool,
    role_sortable: crate::components::sortable::SortableList,
    expressions_state: Entity<ExpressionsPageState>,
    minecraft_bridge: Entity<minecraft_bridge::MinecraftBridgeSettings>,
    space_themes_requested: bool,
    setting_space_theme: bool,
    _invite_ticker: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SpaceSettingsEvent> for SpaceSettingsModal {}

impl SpaceSettingsModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        redirect_to: Option<SpaceSettingsPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let space = client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .cloned();
        let name = cx.new(InputState::new);
        let description = profile::description_input(&rest, cx);
        let description_toolbar = {
            let input = description.clone();
            cx.new(|cx| crate::components::markdown::hover_toolbar::HoverToolbar::new(input, cx))
        };
        let description_emojis = {
            let input = description.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                crate::components::emoji_autocomplete::EmojiAutocomplete::new(
                    input,
                    client_state,
                    rest,
                    None,
                    false,
                    cx,
                )
            })
        };
        name.update(cx, |input, cx| {
            input.set_content(
                space
                    .as_ref()
                    .map(|space| space.name.clone())
                    .unwrap_or_default(),
                window,
                cx,
            )
        });
        description.update(cx, |input, cx| {
            input.set_content(
                space
                    .as_ref()
                    .and_then(|space| space.description.clone())
                    .unwrap_or_default(),
                window,
                cx,
            )
        });
        let ban_search =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("space:bans.searchPlaceholder")));
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let expressions_state = cx.new(|_cx| ExpressionsPageState::default());
        let minecraft_bridge = {
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                minecraft_bridge::MinecraftBridgeSettings::new(
                    space_id,
                    rest,
                    client_state,
                    window,
                    cx,
                )
            })
        };
        let role_search =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("space:roles.searchPlaceholder")));
        let role_name = cx.new(InputState::new);
        let role_permission_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.permissions.searchPlaceholder"))
        });
        let role_member_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.members.searchPlaceholder"))
        });
        let subscriptions = vec![
            cx.subscribe(&name, |modal, _input, _event: &InputStateEvent, cx| {
                modal.profile_error = None;
                cx.notify();
            }),
            cx.subscribe(
                &description,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &ban_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.observe(&cropper, |_modal, _cropper, cx| cx.notify()),
            cx.observe(&expressions_state, |_modal, expressions_state, cx| {
                let pending = expressions_state.update(cx, |state, _cx| state.editor.take());
                if let Some(pending) = pending {
                    cx.emit(SpaceSettingsEvent::EditExpression(Box::new(pending)));
                }
                cx.notify();
            }),
            cx.subscribe(&role_name, |modal, input, _event: &InputStateEvent, cx| {
                let name = input.read(cx).text().to_owned();
                if let Some(draft) = modal.role_draft.as_mut()
                    && draft.name != name
                {
                    draft.name = name;
                }
                cx.notify();
            }),
            cx.subscribe(
                &role_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &role_permission_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &role_member_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.observe(&client_state, |_modal, _state, cx| cx.notify()),
        ];
        let invite_ticker = cx.spawn(async move |modal, cx| {
            loop {
                cx.background_executor()
                    .timer(crate::components::invite_table::INVITE_TICK)
                    .await;
                let Ok(()) = modal.update(cx, |modal, cx| {
                    if modal.page == SpaceSettingsPage::Invites {
                        cx.notify();
                    }
                }) else {
                    break;
                };
            }
        });
        let mut modal = Self {
            rest,
            client_state,
            space_id,
            page: SpaceSettingsPage::Profile,
            name,
            description,
            description_emojis,
            description_toolbar,
            cropper,
            remove_icon: false,
            profile_error: None,
            saving_profile: false,
            copied_invite: None,
            hovered_invite: None,
            deleting_all_invites: false,
            ban_search,
            hovered_ban: None,
            bans_requested: false,
            role_search,
            current_role: None,
            role_tab: roles::RoleTab::Display,
            role_draft: None,
            role_base: None,
            role_name,
            role_permission_search,
            role_member_search,
            role_scroll: ScrollHandle::new(),
            role_group_jump: None,
            role_group_bounds: Rc::new(RefCell::new(Vec::new())),
            creating_role: false,
            updating_role: false,
            reordering_roles: false,
            role_sortable: roles::role_sortable(),
            expressions_state,
            minecraft_bridge,
            space_themes_requested: false,
            setting_space_theme: false,
            _invite_ticker: invite_ticker,
            _subscriptions: subscriptions,
        };
        if let Some(page) = redirect_to {
            modal.select_page(page, cx);
        }
        modal
    }

    fn space<'state>(&self, cx: &'state App) -> Option<&'state Space> {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
    }

    fn select_page(&mut self, page: SpaceSettingsPage, cx: &mut Context<Self>) {
        self.page = page;
        match page {
            SpaceSettingsPage::Invites => crate::components::invite_table::ensure_space_invites(
                &self.rest,
                &self.client_state,
                &self.space_id,
                cx,
            ),
            SpaceSettingsPage::Bans => self.ensure_bans(cx),
            SpaceSettingsPage::Theme => self.ensure_space_themes(cx),
            SpaceSettingsPage::Profile
            | SpaceSettingsPage::MinecraftBridge
            | SpaceSettingsPage::Roles
            | SpaceSettingsPage::Expressions => {}
        }
        cx.notify();
    }

    fn sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let accent = cx.theme().typography.colors.accent;
        let muted = cx.theme().typography.colors.muted;
        let (space_name, bits, is_owner) = {
            let state = self.client_state.read(cx);
            let space = state.spaces.iter().find(|space| space.id == self.space_id);
            let current_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
            (
                space.map(|space| space.name.clone()).unwrap_or_default(),
                state.own_space_permissions(&self.space_id),
                space.is_some_and(|space| {
                    space.owner_id.is_some() && space.owner_id.as_deref() == current_user_id
                }),
            )
        };
        let category_count = SpaceSettingsCategory::ALL.len();
        let mut column: Vec<AnyElement> = Vec::new();
        for (index, category) in SpaceSettingsCategory::ALL.into_iter().enumerate() {
            if category.visible(bits) {
                let header = if category == SpaceSettingsCategory::General {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(accent)
                        .mb(theme_spacing(2.5))
                        .font_family(MONOSPACE_FONT)
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .max_w(px(SPACE_NAME_MAX_WIDTH))
                        .child(space_name.clone())
                } else {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .mb(theme_spacing(1.5))
                        .child(category.title())
                };
                let buttons: Vec<AnyElement> = category
                    .pages()
                    .iter()
                    .copied()
                    .filter(|page| page.visible(bits))
                    .map(|page| {
                        let active = self.page == page;
                        Button::new(
                            SharedString::from(format!("space-settings-page-{}", page.title())),
                            page.title(),
                            ButtonProps {
                                variant: if active {
                                    Variant::Soft
                                } else {
                                    Variant::Plain
                                },
                                disabled: active,
                                horizontal_align: mutualzz_ui::HorizontalAlign::Left,
                                padding: Some(px(SIDEBAR_BUTTON_PADDING)),
                                ..crate::components::button::default_props()
                            },
                        )
                        .start_decorator_rotated(
                            Icon::new(page.icon()).weight(Weight::Fill),
                            if page == SpaceSettingsPage::Roles {
                                0.25
                            } else {
                                0.0
                            },
                        )
                        .on_click(cx.listener(move |modal, _event, _window, cx| {
                            modal.select_page(page, cx)
                        }))
                        .into_any_element()
                    })
                    .collect();
                column.push(
                    div()
                        .flex()
                        .flex_col()
                        .child(header)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(SIDEBAR_BUTTON_GAP))
                                .children(buttons),
                        )
                        .into_any_element(),
                );
            }
            if index + 1 < category_count {
                column.push(
                    mutualzz_ui::divider(
                        DividerProps {
                            line_color: DividerColor::Typography(TypographyColor::Muted),
                            ..DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(CATEGORY_DIVIDER_OPACITY)
                    .into_any_element(),
                );
            }
        }
        let delete_space = is_owner.then(|| {
            Button::new(
                "space-settings-delete-space",
                t("space:actions.deleteSpace"),
                ButtonProps {
                    color: Color::Danger.into(),
                    variant: Variant::Plain,
                    horizontal_align: mutualzz_ui::HorizontalAlign::Left,
                    ..crate::components::button::default_props()
                },
            )
            .end_decorator(Icon::new(IconName::Trash).weight(Weight::Fill))
            .on_click(
                cx.listener(|_modal, _event, _window, cx| cx.emit(SpaceSettingsEvent::DeleteSpace)),
            )
        });
        paper(
            PaperProps {
                elevation: paper::embossed(5, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_l_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .justify_between()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .py(theme_spacing(5.0))
        .px(theme_spacing(2.5))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .children(column),
        )
        .children(delete_space)
        .into_any_element()
    }
}

impl Render for SpaceSettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        if self.space(cx).is_none() {
            cx.emit(SpaceSettingsEvent::Close);
        }
        let sidebar = self.sidebar(cx);
        let page = self.page;
        let editing_role = page == SpaceSettingsPage::Roles && self.current_role.is_some();
        let body = match page {
            SpaceSettingsPage::Profile => self.profile_page(window, cx),
            SpaceSettingsPage::Theme => self.theme_page(window, cx),
            SpaceSettingsPage::MinecraftBridge => self.minecraft_bridge.clone().into_any_element(),
            SpaceSettingsPage::Roles => self.roles_page(window, cx),
            SpaceSettingsPage::Invites => self.invites_page(window, cx),
            SpaceSettingsPage::Expressions => self.expressions_page(window, cx),
            SpaceSettingsPage::Bans => self.bans_page(window, cx),
        };
        paper(
            PaperProps {
                elevation: paper::embossed(3, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .h(viewport.height * MODAL_HEIGHT_FRACTION)
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(sidebar)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .h_full()
                .min_w_0()
                .overflow_hidden()
                .child(
                    paper(
                        PaperProps {
                            elevation: paper::embossed(3, 1),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .border_l_0()
                    .border_t_0()
                    .rounded_tr(px(MODAL_RADIUS))
                    .flex_row()
                    .flex_none()
                    .justify_between()
                    .items_center()
                    .px(theme_spacing(3.0))
                    .py(theme_spacing(4.0))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_family(MONOSPACE_FONT)
                            .child(page.title()),
                    )
                    .child(
                        div().mr(px(HEADER_CLOSE_MARGIN)).child(
                            IconButton::new(
                                "space-settings-close",
                                Icon::new(IconName::X),
                                IconButtonProps {
                                    variant: Variant::Plain,
                                    size: SizeValue::Size(Size::Sm),
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .on_click(cx.listener(
                                |_modal, _event, _window, cx| cx.emit(SpaceSettingsEvent::Close),
                            )),
                        ),
                    ),
                )
                .child(
                    paper(
                        PaperProps {
                            elevation: paper::embossed(2, 1),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .id("space-settings-page")
                    .transition_properties(
                        &[gpui::TransitionProperty::Background],
                        mutualzz_ui::QUICK_TRANSITION,
                        gpui::css_ease,
                    )
                    .border_t_0()
                    .border_l_0()
                    .border_b_0()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .gap(theme_spacing(1.25))
                    .when(page != SpaceSettingsPage::Roles, |page_paper| {
                        page_paper.px(theme_spacing(3.0)).py(theme_spacing(1.0))
                    })
                    .when(editing_role, |page_paper| page_paper.overflow_hidden())
                    .when(!editing_role, |page_paper| page_paper.overflow_y_scroll())
                    .child(body),
                ),
        )
        .child(self.description_emojis.clone())
        .child(self.description_toolbar.clone())
    }
}
