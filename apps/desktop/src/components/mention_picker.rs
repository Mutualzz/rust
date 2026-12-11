use mutualzz_i18n::{t, t_args};
use std::collections::HashSet;

use gpui::{
    AnyElement, Bounds, Context, Entity, FontWeight, SharedString, Subscription, Window, anchored,
    deferred, div, point, prelude::*,
};
use mutualzz_client::mentions::{
    MentionCandidate, MentionKind, MentionQuery, MentionSources, mention_candidates, mention_query,
};
use mutualzz_client::permissions::PERMISSION_MENTION_EVERYONE;
use mutualzz_client::{ClientState, MemberListRow, RestClient};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, InputState, PaperProps, StyledTypography, SurfaceLayers, resolve_paper_styles,
};
use mutualzz_ui_core::{TypographyLevel, dynamic_elevation, theme_spacing};

use crate::components::paper;
use crate::components::user::user_avatar::user_avatar;
use crate::fonts::monospace_font;
use crate::stores::member_search;

const PICKER_GAP: f32 = 20.0;
const PICKER_RADIUS: f32 = 8.0;
const PICKER_ELEVATION: i8 = 1;
const PICKER_ELEVATION_EMBOSSED: i8 = 3;
const ROW_ELEVATION: i8 = 1;
const ROW_SELECTED_ELEVATION: i8 = 3;
const ROW_HOVER_ELEVATION: i8 = 5;
const AVATAR_SIZE: f32 = 36.0;
const PICKER_PRIORITY: usize = 2;

pub struct MentionPicker {
    input: Entity<InputState>,
    client_state: Entity<ClientState>,
    rest: RestClient,
    space_id: Option<String>,
    channel_id: String,
    query: Option<MentionQuery>,
    dismissed: Option<MentionQuery>,
    selected: usize,
    candidates: Vec<(MentionCandidate, Option<User>)>,
    interceptor: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl MentionPicker {
    pub fn new(
        input: Entity<InputState>,
        client_state: Entity<ClientState>,
        rest: RestClient,
        space_id: Option<String>,
        channel_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let input_subscription = cx.observe(&input, |picker, _input, cx| picker.refresh(cx));
        let state_subscription = cx.observe(&client_state, |picker, _state, cx| {
            if picker.query.is_some() {
                picker.refresh_candidates(cx);
                cx.notify();
            }
        });
        Self {
            input,
            client_state,
            rest,
            space_id,
            channel_id,
            query: None,
            dismissed: None,
            selected: 0,
            candidates: Vec::new(),
            interceptor: None,
            _subscriptions: [input_subscription, state_subscription],
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let selection = input.selected_range();
        let mut query = selection
            .is_empty()
            .then(|| mention_query(input.text(), selection.end))
            .flatten();
        if self.dismissed.is_some() {
            if self.dismissed == query {
                query = None;
            } else {
                self.dismissed = None;
            }
        }
        if query == self.query {
            return;
        }
        let search_changed = query.as_ref().map(|query| &query.search)
            != self.query.as_ref().map(|query| &query.search);
        if search_changed {
            self.selected = 0;
            if let (Some(space_id), Some(query)) = (self.space_id.clone(), query.as_ref()) {
                member_search::search(&self.client_state, &space_id, &query.search, cx);
            }
        }
        self.query = query;
        self.refresh_candidates(cx);
        self.sync_interceptor(cx);
        cx.notify();
    }

    fn sync_interceptor(&mut self, cx: &mut Context<Self>) {
        if self.query.is_none() {
            self.interceptor = None;
            return;
        }
        if self.interceptor.is_some() {
            return;
        }
        let picker = cx.weak_entity();
        self.interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.clone();
            if !matches!(key.as_str(), "down" | "up" | "enter" | "tab" | "escape") {
                return;
            }
            let _ = picker.update(cx, |picker, cx| picker.handle_key(&key, window, cx));
        }));
    }

    fn refresh_candidates(&mut self, cx: &mut Context<Self>) {
        let Some(query) = self.query.as_ref() else {
            self.candidates.clear();
            return;
        };
        let state = self.client_state.read(cx);
        let mut users: Vec<(MentionCandidate, Option<User>)> = Vec::new();
        let mut seen = HashSet::new();
        let mut push_user = |user: &User, users: &mut Vec<(MentionCandidate, Option<User>)>| {
            if !seen.insert(user.id.clone()) {
                return;
            }
            users.push((
                MentionCandidate {
                    kind: MentionKind::User,
                    id: user.id.clone(),
                    display_name: user.display_name().to_owned(),
                    username: Some(user.username.clone()),
                },
                Some(user.clone()),
            ));
        };
        let mut roles = Vec::new();
        let mut can_mention_everyone = false;
        match self.space_id.as_deref() {
            Some(space_id) => {
                let window_members = state
                    .member_list_windows
                    .get(space_id)
                    .into_iter()
                    .flat_map(|window| window.rows.iter().flatten())
                    .filter_map(|row| match row {
                        MemberListRow::Member(member) => member.user.as_ref(),
                        MemberListRow::Group(_) => None,
                    });
                let searched = state
                    .searched_members
                    .get(space_id)
                    .into_iter()
                    .flat_map(|members| members.values())
                    .filter_map(|member| member.user.as_ref());
                for user in window_members.chain(searched) {
                    push_user(user, &mut users);
                }
                can_mention_everyone =
                    state.has_channel_permission(&self.channel_id, PERMISSION_MENTION_EVERYONE);
                if let Some(space) = state.spaces.iter().find(|space| space.id == space_id) {
                    roles = space
                        .roles
                        .iter()
                        .flatten()
                        .filter(|role| role.mentionable || can_mention_everyone)
                        .filter(|role| role.id != space.id)
                        .map(|role| MentionCandidate {
                            kind: MentionKind::Role,
                            id: role.id.clone(),
                            display_name: format!(
                                "@{}",
                                mutualzz_client::role_name_plain(&role.name)
                            ),
                            username: None,
                        })
                        .collect();
                }
            }
            None => {
                let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
                if let Some(channel) = state.channels.get(&self.channel_id) {
                    for user in channel.recipients.iter().flatten() {
                        if Some(&user.id) != current_user_id.as_ref() {
                            push_user(user, &mut users);
                        }
                    }
                }
            }
        }
        let user_lookup: Vec<(String, User)> = users
            .iter()
            .filter_map(|(candidate, user)| user.clone().map(|user| (candidate.id.clone(), user)))
            .collect();
        let filtered = mention_candidates(
            &query.search,
            MentionSources {
                users: users
                    .into_iter()
                    .map(|(candidate, _user)| candidate)
                    .collect(),
                roles,
                in_space: self.space_id.is_some(),
                can_mention_everyone,
            },
        );
        self.candidates = filtered
            .into_iter()
            .map(|candidate| {
                let user = (candidate.kind == MentionKind::User)
                    .then(|| {
                        user_lookup
                            .iter()
                            .find(|(id, _user)| *id == candidate.id)
                            .map(|(_id, user)| user.clone())
                    })
                    .flatten();
                (candidate, user)
            })
            .collect();
        self.selected = self.selected.min(self.candidates.len().saturating_sub(1));
    }

    fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_none() || !self.input.read(cx).is_focused(window) {
            return;
        }
        cx.stop_propagation();
        match key {
            "down" => {
                self.selected = (self.selected + 1).min(self.candidates.len().saturating_sub(1));
                cx.notify();
            }
            "up" => {
                self.selected = self.selected.saturating_sub(1);
                cx.notify();
            }
            "enter" | "tab" => {
                if let Some((candidate, _user)) = self.candidates.get(self.selected).cloned() {
                    self.select(candidate, window, cx);
                }
            }
            "escape" => {
                self.dismissed = self.query.take();
                self.candidates.clear();
                self.sync_interceptor(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn candidate_roles(
        &self,
        candidate: &MentionCandidate,
        cx: &gpui::App,
    ) -> (
        Option<mutualzz_protocol::Role>,
        Option<mutualzz_protocol::Role>,
    ) {
        let Some(space_id) = self.space_id.as_deref() else {
            return (None, None);
        };
        let state = self.client_state.read(cx);
        let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
            return (None, None);
        };
        match candidate.kind {
            MentionKind::Role => (
                space
                    .roles
                    .iter()
                    .flatten()
                    .find(|role| role.id == candidate.id)
                    .cloned(),
                None,
            ),
            MentionKind::User => {
                let window_member = state
                    .member_list_windows
                    .get(space_id)
                    .into_iter()
                    .flat_map(|window| window.rows.iter().flatten())
                    .find_map(|row| match row {
                        MemberListRow::Member(member) if member.user_id == candidate.id => {
                            Some(member.as_ref())
                        }
                        _ => None,
                    });
                let member = window_member.or_else(|| {
                    state
                        .searched_members
                        .get(space_id)
                        .and_then(|members| members.get(&candidate.id))
                });
                let icon_role = member.and_then(|member| {
                    mutualzz_client::icon_role(
                        space,
                        member
                            .roles
                            .iter()
                            .flatten()
                            .map(|member_role| member_role.role_id.as_str()),
                    )
                    .cloned()
                });
                (None, icon_role)
            }
            _ => (None, None),
        }
    }

    fn select(&mut self, candidate: MentionCandidate, window: &mut Window, cx: &mut Context<Self>) {
        let Some(query) = self.query.take() else {
            return;
        };
        self.candidates.clear();
        self.sync_interceptor(cx);
        let inserted = format!("{} ", candidate.token());
        self.input.update(cx, |input, cx| {
            input.replace_range(query.range, &inserted, window, cx);
        });
        cx.notify();
    }

    fn render_row(
        &self,
        index: usize,
        candidate: &MentionCandidate,
        user: Option<&User>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (mention_role, icon_role) = self.candidate_roles(candidate, cx);
        let role_icon = match &mention_role {
            Some(role) => crate::components::role::role_icon::role_icon(
                Some(role),
                crate::components::role::role_icon::RoleIconProps {
                    respect_setting: false,
                    with_tooltip: false,
                    ..crate::components::role::role_icon::RoleIconProps::new(
                        format!("mention-role-icon-{}", candidate.id),
                        gpui::px(TypographyLevel::BodyMd.style().font_size * 1.25),
                    )
                },
                cx,
            ),
            None => crate::components::role::role_icon::role_icon(
                icon_role.as_ref(),
                crate::components::role::role_icon::RoleIconProps {
                    with_tooltip: false,
                    ..crate::components::role::role_icon::RoleIconProps::new(
                        format!("mention-user-role-icon-{}", candidate.id),
                        gpui::px(TypographyLevel::BodyMd.style().font_size * 1.25),
                    )
                },
                cx,
            ),
        };
        let primary_text = cx.theme().typography.colors.primary;
        let candidate_label = match &mention_role {
            Some(role) => crate::components::role::role_name::role_name(
                crate::components::role::role_name::RoleNameProps {
                    id: SharedString::from(format!("mention-role-name-{}", role.id)),
                    name: &role.name,
                    text_color: role
                        .color
                        .as_deref()
                        .and_then(mutualzz_ui_core::parse_color)
                        .unwrap_or(primary_text),
                    level: Some(TypographyLevel::BodySm),
                    name_style: None,
                    prefix: Some("@"),
                    font_scale: 1.0,
                    font_weight: None,
                },
                window,
                cx,
            ),
            None => candidate.display_name.clone().into_any_element(),
        };
        let theme = cx.theme();
        let elevation = if index == self.selected {
            ROW_SELECTED_ELEVATION
        } else {
            ROW_ELEVATION
        };
        let styles = resolve_paper_styles(
            theme,
            &PaperProps {
                elevation,
                ..PaperProps::default()
            },
        );
        let hover = dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION);
        let secondary = theme.typography.colors.secondary;
        let detail = match candidate.kind {
            MentionKind::Role => t("chat:mentions.notifyRole").to_owned(),
            MentionKind::Everyone => t("chat:mentions.notifyEveryone").to_owned(),
            MentionKind::Here => t("chat:mentions.notifyHere").to_owned(),
            MentionKind::User => candidate
                .username
                .clone()
                .unwrap_or_else(|| "unknown".to_owned()),
        };
        let selected = candidate.clone();
        let element = div()
            .id(SharedString::from(format!(
                "mention-candidate-{:?}-{}",
                candidate.kind, candidate.id
            )))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(1.25))
            .py(theme_spacing(2.0))
            .px(theme_spacing(1.25))
            .rounded(gpui::px(PICKER_RADIUS))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |picker, _event, window, cx| {
                    cx.stop_propagation();
                    picker.select(selected.clone(), window, cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .when(candidate.kind == MentionKind::User, |row| {
                        row.child(user_avatar(user, &self.rest, AVATAR_SIZE, false, cx))
                    })
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(candidate_label),
                    )
                    .children(role_icon),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(secondary)
                    .child(detail),
            );
        mutualzz_ui::surface(
            div().rounded(gpui::px(PICKER_RADIUS)),
            SurfaceLayers {
                shadow: None,
                background: styles.background,
                gradient: styles.gradient,
                ..SurfaceLayers::default()
            },
        )
        .child(element)
        .into_any_element()
    }
}

impl Render for MentionPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(query) = self.query.clone() else {
            return div().into_any_element();
        };
        if self.candidates.is_empty() {
            return div().into_any_element();
        }
        let input = self.input.read(cx);
        let (Some(field), Some(caret)) = (input.bounds(), input.caret_bounds()) else {
            return div().into_any_element();
        };
        let target = Bounds::from_corners(
            point(field.left(), caret.top() - gpui::px(PICKER_GAP)),
            point(field.right(), caret.bottom() + gpui::px(PICKER_GAP)),
        );
        let secondary = cx.theme().typography.colors.secondary;
        let header = if query.search.is_empty() {
            t("chat:mentions.members").to_owned()
        } else {
            t_args("chat:mentions.membersMatching", &[("query", &query.search)])
        };
        let candidates = self.candidates.clone();
        let rows: Vec<AnyElement> = candidates
            .iter()
            .enumerate()
            .map(|(index, (candidate, user))| {
                self.render_row(index, candidate, user.as_ref(), window, cx)
            })
            .collect();
        deferred(
            anchored()
                .attach(target, gpui::Anchor::TopLeft)
                .anchor(gpui::Anchor::BottomLeft)
                .child(
                    div()
                        .relative()
                        .w(field.size.width)
                        .child(
                            mutualzz_ui::paper(
                                PaperProps {
                                    elevation: paper::embossed(
                                        PICKER_ELEVATION_EMBOSSED,
                                        PICKER_ELEVATION,
                                    ),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .flex_col()
                            .w_full()
                            .rounded(gpui::px(PICKER_RADIUS))
                            .py(theme_spacing(2.0))
                            .px(theme_spacing(2.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(secondary)
                                    .font_family(monospace_font())
                                    .mb(theme_spacing(2.5))
                                    .child(header),
                            )
                            .children(rows),
                        )
                        .child(mutualzz_ui::occluder()),
                ),
        )
        .with_priority(PICKER_PRIORITY)
        .into_any_element()
    }
}
