use mutualzz_i18n::{t, t_args};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, FocusHandle, Focusable, FontWeight,
    KeyBinding, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Size,
    Window, actions, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_protocol::{ProfileBlock, User, UserProfile};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, DividerOrientation,
    DividerProps, IconButton, IconButtonProps, PaperProps, PaperVariant, StyledTypography, divider,
};
use mutualzz_ui_core::profile_canvas::{
    BlockRect, CanvasRect, PROFILE_CANVAS_REF_WIDTH, ProfileBlockKind, align_block_horizontally,
    align_block_vertically, snap_block_to_grid,
};
use mutualzz_ui_core::{Color, Size as ControlSize, SizeValue, TypographyLevel, Variant};

use crate::components::context_menu::ContextMenu;
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_block_inspector::{
    BlockPanelTab, profile_block_inspector,
};
use crate::components::profile::editor::profile_layers_panel::{
    layer_sortable, profile_layers_panel,
};
use crate::components::profile::editor::utils::block_arrange::{
    BlockAlignment, BlockDistribution, align_blocks, create_block_copies, distribute_blocks,
    nudge_blocks,
};
use crate::components::profile::editor::utils::block_groups::{group_blocks, ungroup_blocks};
use crate::components::profile::editor::utils::default_block::{
    PALETTE_BLOCKS, add_block_at_point,
};
use crate::components::profile::editor::utils::draft_history::DraftHistory;
use crate::components::profile::editor::utils::profile_editor::{
    ProfileDraft, draft_from_profile, empty_draft, save_payload, validate_draft_for_save,
};
use crate::components::profile::viewer::profile_viewer_page::{CanvasInput, profile_canvas};
use crate::stores::profile_store;

actions!(
    profile_editor,
    [
        UndoEdit,
        RedoEdit,
        DeleteSelection,
        CopyBlocks,
        PasteBlocks,
        DuplicateBlocks,
        GroupBlocks,
        UngroupBlocks,
        NudgeLeft,
        NudgeRight,
        NudgeUp,
        NudgeDown
    ]
);

const KEY_CONTEXT: &str = "ProfileEditor";
const MIN_ZOOM: f32 = 0.4;
const MAX_ZOOM: f32 = 1.0;
const ZOOM_STEP: f32 = 0.04;
const DEFAULT_ZOOM: f32 = 0.88;
const FIT_MARGIN: f32 = 24.0;
const GRID_STEPS: [f64; 5] = [1.0, 2.0, 4.0, 5.0, 8.0];
const DEFAULT_GRID_STEP: f64 = 4.0;
const NUDGE_PIXELS: f64 = 4.0;
const NUDGE_PIXELS_LARGE: f64 = 20.0;
const SIDE_PANEL_WIDTH: f32 = 300.0;
const PANEL_RADIUS: f32 = 12.0;
const PANEL_ELEVATION: i8 = 1;
const PANEL_ELEVATION_EMBOSSED: i8 = 5;
const TOOLBAR_DIVIDER_HEIGHT: f32 = 20.0;
const TOOLBAR_DIVIDER_OPACITY: f32 = 0.5;
const ZOOM_LABEL_WIDTH: f32 = 40.0;
const ZOOM_LABEL_OPACITY: f32 = 0.8;
const GRID_STEP_WIDTH: f32 = 22.0;
const GRID_STEP_RADIUS: f32 = 6.0;
const INACTIVE_GRID_OPACITY: f32 = 0.45;
const RAIL_LABEL_SIZE: f32 = 11.0;
const PALETTE_ITEM_RADIUS: f32 = 10.0;
const PALETTE_GAP: f32 = 6.0;
const PALETTE_COLUMNS: usize = 3;
const SOFT_BACKGROUND_ALPHA: u8 = 10;
const PALETTE_DRAG_ACTIVATION_DISTANCE: f32 = 6.0;
const PALETTE_DRAGGING_OPACITY: f32 = 0.5;
const DROP_OUTLINE_WIDTH: f32 = 2.0;
const DROP_OUTLINE_RADIUS: f32 = 12.0;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-z", UndoEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-z", RedoEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-y", RedoEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("delete", DeleteSelection, Some(KEY_CONTEXT)),
        KeyBinding::new("backspace", DeleteSelection, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-c", CopyBlocks, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-v", PasteBlocks, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-d", DuplicateBlocks, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-g", GroupBlocks, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-g", UngroupBlocks, Some(KEY_CONTEXT)),
        KeyBinding::new("left", NudgeLeft, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-left", NudgeLeft, Some(KEY_CONTEXT)),
        KeyBinding::new("right", NudgeRight, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-right", NudgeRight, Some(KEY_CONTEXT)),
        KeyBinding::new("up", NudgeUp, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-up", NudgeUp, Some(KEY_CONTEXT)),
        KeyBinding::new("down", NudgeDown, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-down", NudgeDown, Some(KEY_CONTEXT)),
    ]);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Edit,
    Page,
    Popout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftPanel {
    Add,
    Layers,
    Page,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorConfirm {
    Leave,
    Reset,
}

pub fn clamp_zoom(value: f32) -> f32 {
    ((value * 100.0).round() / 100.0).clamp(MIN_ZOOM, MAX_ZOOM)
}

pub fn fit_zoom(width: f32, height: f32) -> f32 {
    if width <= 0.0 || height <= 0.0 {
        return DEFAULT_ZOOM;
    }
    clamp_zoom(((width - FIT_MARGIN) / PROFILE_CANVAS_REF_WIDTH as f32).min(MAX_ZOOM))
}

pub struct PaletteDrag {
    kind: ProfileBlockKind,
    press: Point<Pixels>,
    item_bounds: Bounds<Pixels>,
    current: Point<Pixels>,
    active: bool,
}

impl PaletteDrag {
    fn translated(&self) -> Bounds<Pixels> {
        Bounds {
            origin: self.item_bounds.origin + (self.current - self.press),
            size: self.item_bounds.size,
        }
    }
}

pub type MessagesPatcher = Rc<dyn Fn(mutualzz_protocol::MessagePreferencesPatch, &mut App)>;

pub struct ProfileEditorState {
    rest: RestClient,
    pub(crate) history: DraftHistory<ProfileDraft>,
    pub(crate) canvas: crate::components::profile::editor::profile_editor_canvas::CanvasInteraction,
    pub(crate) block_menu: Entity<ContextMenu>,
    pub(crate) block_menu_target: Option<String>,
    clipboard: Vec<ProfileBlock>,
    pub(crate) layer_sortable: crate::components::sortable::SortableList,
    palette_drag: Option<PaletteDrag>,
    pub(crate) block_tab: BlockPanelTab,
    pub(crate) page_tab: crate::components::profile::editor::profile_page_inspector::PagePanelTab,
    pub(crate) theme_picker_open: bool,
    pub(crate) music_player: Option<(
        mutualzz_client::profile::music::ProfileMusic,
        Entity<crate::components::profile::shared::profile_music_player::ProfileMusicPlayer>,
    )>,
    pub(crate) pending_delete_version: Option<String>,
    pub(crate) deleting_version: bool,
    pub(crate) theme_search: String,
    pub(crate) theme_picker_trigger:
        crate::components::profile::editor::profile_editor_popover::TriggerBounds,
    pub(crate) client_state: Option<Entity<mutualzz_client::ClientState>>,
    pub(crate) patch_messages: Option<MessagesPatcher>,
    pub(crate) gallery_sortable: crate::components::sortable::SortableList,
    pub(crate) badges_sortable: crate::components::sortable::SortableList,
    pub(crate) gallery_url_draft: String,
    pub(crate) music_search:
        crate::components::profile::editor::profile_block_music_picker::MusicSearch,
    pub(crate) page_music_search:
        crate::components::profile::editor::profile_block_music_picker::MusicSearch,
    pub(crate) uploading_block_asset:
        Option<crate::components::profile::editor::profile_asset_upload::BlockAsset>,
    pub(crate) picker_modal:
        Option<crate::components::profile::editor::profile_picker_modal::PickerModal>,
    viewport_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub selected_block_ids: Vec<String>,
    zoom: f32,
    fit_zoom: f32,
    zoom_initialized: bool,
    pub(crate) snap_to_grid: bool,
    pub(crate) grid_step: f64,
    panels_visible: bool,
    view_mode: ViewMode,
    left_panel: Option<LeftPanel>,
    pub saving: bool,
    pub confirm: Option<EditorConfirm>,
    pub resetting: bool,
    viewport: Option<Size<Pixels>>,
    pub opened_at: Instant,
    focus_handle: FocusHandle,
    pub preview_composer: Entity<mutualzz_ui::InputState>,
}

impl Focusable for ProfileEditorState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ProfileEditorState {
    pub fn new(rest: RestClient, cx: &mut Context<Self>) -> Self {
        profile_store::resolve_own(&rest, cx);
        Self {
            rest,
            history: DraftHistory::new(None),
            canvas: Default::default(),
            block_menu: ContextMenu::entity(cx),
            block_menu_target: None,
            clipboard: Vec::new(),
            layer_sortable: layer_sortable(),
            palette_drag: None,
            block_tab: BlockPanelTab::default(),
            page_tab: Default::default(),
            theme_picker_open: false,
            music_player: None,
            pending_delete_version: None,
            deleting_version: false,
            theme_search: String::new(),
            theme_picker_trigger: Default::default(),
            client_state: None,
            patch_messages: None,
            picker_modal: None,
            uploading_block_asset: None,
            music_search: Default::default(),
            page_music_search: Default::default(),
            gallery_sortable:
                crate::components::profile::editor::profile_gallery_inspector::gallery_sortable(),
            badges_sortable:
                crate::components::profile::editor::profile_badges_panel::badges_sortable(),
            gallery_url_draft: String::new(),
            viewport_bounds: Default::default(),
            selected_block_ids: Vec::new(),
            zoom: DEFAULT_ZOOM,
            fit_zoom: DEFAULT_ZOOM,
            zoom_initialized: false,
            snap_to_grid: false,
            grid_step: DEFAULT_GRID_STEP,
            panels_visible: true,
            view_mode: ViewMode::Edit,
            left_panel: None,
            saving: false,
            confirm: None,
            resetting: false,
            viewport: None,
            opened_at: Instant::now(),
            focus_handle: cx.focus_handle(),
            preview_composer: cx.new(mutualzz_ui::InputState::new),
        }
    }

    pub fn draft(&self) -> Option<&ProfileDraft> {
        self.history.present()
    }

    fn sync_profile(&mut self, profile: &UserProfile, preview: Option<ProfileDraft>) {
        if self.history.present().is_none() {
            self.history
                .reset(Some(preview.unwrap_or_else(|| draft_from_profile(profile))));
            self.selected_block_ids.clear();
        }
    }

    pub fn is_dirty(&self, profile: &UserProfile) -> bool {
        self.history
            .present()
            .is_some_and(|draft| *draft != draft_from_profile(profile))
    }

    fn set_viewport(&mut self, size: Size<Pixels>, cx: &mut Context<Self>) {
        if self.viewport == Some(size) {
            return;
        }
        self.viewport = Some(size);
        let next_fit = fit_zoom(f32::from(size.width), f32::from(size.height));
        let previous_fit = self.fit_zoom;
        self.fit_zoom = next_fit;
        if !self.zoom_initialized {
            self.zoom_initialized = true;
            self.zoom = next_fit;
        } else if (self.zoom - previous_fit).abs() < f32::EPSILON {
            self.zoom = next_fit;
        }
        cx.notify();
    }

    fn canvas_rect(&self) -> CanvasRect {
        let height = self.viewport.map_or(0.0, |viewport| {
            f64::from((f32::from(viewport.height) / self.zoom).floor())
        });
        CanvasRect {
            width: PROFILE_CANVAS_REF_WIDTH,
            height,
        }
    }

    fn palette_drag_over(&self) -> bool {
        let Some(drag) = self.palette_drag.as_ref().filter(|drag| drag.active) else {
            return false;
        };
        self.viewport_bounds
            .get()
            .is_some_and(|viewport| viewport.intersects(&drag.translated()))
    }

    fn palette_drag_move(&mut self, position: Point<Pixels>) {
        let Some(drag) = self.palette_drag.as_mut() else {
            return;
        };
        drag.current = position;
        let distance = drag.current - drag.press;
        if !drag.active
            && f32::from(distance.x).hypot(f32::from(distance.y))
                >= PALETTE_DRAG_ACTIVATION_DISTANCE
        {
            drag.active = true;
        }
    }

    fn palette_drag_end(&mut self, cx: &mut Context<Self>) {
        let over = self.palette_drag_over();
        let Some(drag) = self.palette_drag.take() else {
            return;
        };
        if !over {
            return;
        }
        let Some(point) = self.canvas_point(drag.translated().center()) else {
            return;
        };
        self.add_block(drag.kind, Some(point), cx);
    }

    fn add_block(
        &mut self,
        kind: ProfileBlockKind,
        point: Option<(f64, f64)>,
        cx: &mut Context<Self>,
    ) {
        let canvas = self.canvas_rect();
        let snap = self.snap_to_grid.then_some(self.grid_step);
        let mut added_id = None;
        self.history.update(Instant::now(), |draft| {
            let mut blocks = add_block_at_point(&draft.blocks, kind, canvas, point);
            if let (Some(step), Some(added)) = (snap, blocks.last_mut()) {
                let snapped = mutualzz_ui_core::profile_canvas::snap_block_to_grid(
                    kind,
                    mutualzz_ui_core::profile_canvas::BlockRect {
                        x: added.x,
                        y: added.y,
                        width: added.width,
                        height: added.height,
                    },
                    step,
                );
                added.x = snapped.x;
                added.y = snapped.y;
                added.width = snapped.width;
                added.height = snapped.height;
            }
            added_id = blocks.last().map(|block| block.id.clone());
            draft.blocks = blocks;
        });
        if let Some(added_id) = added_id {
            self.selected_block_ids = vec![added_id];
        }
        cx.notify();
    }

    fn delete_selection(&mut self, cx: &mut Context<Self>) {
        if self.view_mode != ViewMode::Edit || self.selected_block_ids.is_empty() {
            return;
        }
        let selected = std::mem::take(&mut self.selected_block_ids);
        self.history.update(Instant::now(), |draft| {
            draft.blocks.retain(|block| !selected.contains(&block.id));
        });
        cx.notify();
    }

    pub fn with_messages_patcher(mut self, patcher: MessagesPatcher) -> Self {
        self.patch_messages = Some(patcher);
        self
    }

    pub(crate) fn focus_editor(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    fn sync_draft_music(&mut self, profile: &UserProfile, cx: &mut Context<Self>) {
        use mutualzz_client::profile::music::{
            DraftMusicFields, ProfileMusic, draft_profile_music,
        };
        let Some(draft) = self.draft() else {
            return;
        };
        let saved = profile.profile_music.as_ref().and_then(ProfileMusic::parse);
        let music = draft_profile_music(
            DraftMusicFields {
                url: draft.profile_music_url.as_deref(),
                track_id: draft.profile_music_track_id.as_deref(),
                track_selection: draft.profile_music_track_selection.as_ref(),
            },
            saved.as_ref(),
        );
        let unchanged = match (&music, &self.music_player) {
            (Some(music), Some((current, _player))) => music == current,
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            return;
        }
        let owner_id = profile.user_id.clone();
        let rest = self.rest.clone();
        self.music_player = music.map(|music| {
            let player_music = music.clone();
            let player = cx.new(|cx| {
                crate::components::profile::shared::profile_music_player::ProfileMusicPlayer::new(
                    player_music,
                    owner_id,
                    rest,
                    false,
                    cx,
                )
            });
            (music, player)
        });
        cx.notify();
    }

    pub(crate) fn update_draft(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ProfileDraft),
    ) {
        self.history.update(Instant::now(), change);
        cx.notify();
    }

    pub(crate) fn rest(&self) -> &RestClient {
        &self.rest
    }

    pub(crate) fn selected_block(&self) -> Option<ProfileBlock> {
        if self.selected_block_ids.len() != 1 {
            return None;
        }
        self.draft()?
            .blocks
            .iter()
            .find(|block| block.id == self.selected_block_ids[0])
            .cloned()
    }

    pub(crate) fn update_selected_block(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ProfileBlock),
    ) {
        let Some(selected_id) = self.selected_block().map(|block| block.id) else {
            return;
        };
        self.history.update(Instant::now(), |draft| {
            if let Some(block) = draft
                .blocks
                .iter_mut()
                .find(|block| block.id == selected_id)
            {
                change(block);
            }
        });
        cx.notify();
    }

    pub(crate) fn update_selected_appearance(
        &mut self,
        appearance: Option<mutualzz_protocol::ProfileBlockAppearance>,
        cx: &mut Context<Self>,
    ) {
        let selected = self.selected_block_ids.clone();
        self.history.update(Instant::now(), |draft| {
            for block in draft
                .blocks
                .iter_mut()
                .filter(|block| selected.contains(&block.id))
            {
                block.appearance = appearance.clone();
            }
        });
        cx.notify();
    }

    pub(crate) fn layer_selected_block(&mut self, up: bool, cx: &mut Context<Self>) {
        let Some(selected) = self.selected_block() else {
            return;
        };
        let Some(draft) = self.draft() else {
            return;
        };
        let mut sorted = draft.blocks.clone();
        sorted.sort_by(|first, second| first.z_index.total_cmp(&second.z_index));
        let Some(index) = sorted.iter().position(|block| block.id == selected.id) else {
            return;
        };
        let swap_index = if up {
            index + 1
        } else if index == 0 {
            return;
        } else {
            index - 1
        };
        let Some(swap) = sorted.get(swap_index) else {
            return;
        };
        let (current_id, current_z) = (sorted[index].id.clone(), sorted[index].z_index);
        let (swap_id, swap_z) = (swap.id.clone(), swap.z_index);
        self.set_blocks(cx, |blocks| {
            blocks
                .iter()
                .cloned()
                .map(|mut block| {
                    if block.id == current_id {
                        block.z_index = swap_z;
                    } else if block.id == swap_id {
                        block.z_index = current_z;
                    }
                    block
                })
                .collect()
        });
    }

    pub(crate) fn delete_selected_block(&mut self, cx: &mut Context<Self>) {
        let Some(selected) = self.selected_block() else {
            return;
        };
        self.set_blocks(cx, |blocks| {
            blocks
                .iter()
                .filter(|block| block.id != selected.id)
                .cloned()
                .collect()
        });
        self.selected_block_ids.clear();
    }

    fn is_editing(&self) -> bool {
        self.view_mode == ViewMode::Edit
    }

    fn selected_blocks(&self) -> Vec<ProfileBlock> {
        self.draft()
            .map(|draft| {
                draft
                    .blocks
                    .iter()
                    .filter(|block| self.selected_block_ids.contains(&block.id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn set_blocks(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&[ProfileBlock]) -> Vec<ProfileBlock>,
    ) {
        self.history.update(Instant::now(), |draft| {
            draft.blocks = change(&draft.blocks);
        });
        cx.notify();
    }

    fn update_block(
        &mut self,
        block_id: &str,
        cx: &mut Context<Self>,
        updater: impl Fn(BlockRect, ProfileBlockKind) -> BlockRect,
    ) {
        self.history.update(Instant::now(), |draft| {
            for block in draft.blocks.iter_mut().filter(|block| block.id == block_id) {
                let Some(kind) = ProfileBlockKind::from_type_name(block.content.type_name()) else {
                    continue;
                };
                let next = updater(
                    BlockRect {
                        x: block.x,
                        y: block.y,
                        width: block.width,
                        height: block.height,
                    },
                    kind,
                );
                block.x = next.x;
                block.y = next.y;
                block.width = next.width;
                block.height = next.height;
            }
        });
        cx.notify();
    }

    pub(crate) fn align_selection(&mut self, alignment: BlockAlignment, cx: &mut Context<Self>) {
        let selected = self.selected_block_ids.clone();
        let canvas = self.canvas_rect();
        self.set_blocks(cx, |blocks| {
            align_blocks(blocks, &selected, alignment, canvas)
        });
    }

    pub(crate) fn distribute_selection(
        &mut self,
        distribution: BlockDistribution,
        cx: &mut Context<Self>,
    ) {
        let selected = self.selected_block_ids.clone();
        let canvas = self.canvas_rect();
        self.set_blocks(cx, |blocks| {
            distribute_blocks(blocks, &selected, distribution, canvas)
        });
    }

    pub(crate) fn group_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.selected_block_ids.clone();
        self.set_blocks(cx, |blocks| group_blocks(blocks, &selected));
    }

    pub(crate) fn ungroup_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.selected_block_ids.clone();
        self.set_blocks(cx, |blocks| ungroup_blocks(blocks, &selected));
    }

    fn insert_block_copies(
        &mut self,
        sources: &[ProfileBlock],
        cx: &mut Context<Self>,
    ) -> Vec<ProfileBlock> {
        let Some(draft) = self.draft() else {
            return Vec::new();
        };
        if sources.is_empty() {
            return Vec::new();
        }
        let copies = create_block_copies(&draft.blocks, sources);
        if copies.is_empty() {
            return copies;
        }
        let appended = copies.clone();
        self.set_blocks(cx, |blocks| {
            blocks.iter().cloned().chain(appended).collect()
        });
        self.selected_block_ids = copies.iter().map(|block| block.id.clone()).collect();
        copies
    }

    fn menu_target_ids(&self, block_id: &str) -> Vec<String> {
        if self.selected_block_ids.iter().any(|id| id == block_id) {
            self.selected_block_ids.clone()
        } else {
            vec![block_id.to_owned()]
        }
    }

    pub(crate) fn align_menu_block(&mut self, horizontal: bool, cx: &mut Context<Self>) {
        let Some(block_id) = self.block_menu_target.clone() else {
            return;
        };
        let canvas = self.canvas_rect();
        self.update_block(&block_id, cx, |rect, kind| {
            if horizontal {
                align_block_horizontally(kind, rect)
            } else {
                align_block_vertically(kind, rect, Some(canvas))
            }
        });
    }

    pub(crate) fn snap_menu_block(&mut self, cx: &mut Context<Self>) {
        let Some(block_id) = self.block_menu_target.clone() else {
            return;
        };
        let step = self.grid_step;
        self.update_block(&block_id, cx, |rect, kind| {
            snap_block_to_grid(kind, rect, step)
        });
    }

    pub(crate) fn delete_menu_block(&mut self, cx: &mut Context<Self>) {
        let Some(block_id) = self.block_menu_target.take() else {
            return;
        };
        let ids_to_delete = self.menu_target_ids(&block_id);
        self.set_blocks(cx, |blocks| {
            blocks
                .iter()
                .filter(|block| !ids_to_delete.contains(&block.id))
                .cloned()
                .collect()
        });
        self.selected_block_ids
            .retain(|selected_id| !ids_to_delete.contains(selected_id));
    }

    pub(crate) fn duplicate_menu_block(&mut self, cx: &mut Context<Self>) {
        let Some(block_id) = self.block_menu_target.clone() else {
            return;
        };
        let Some(draft) = self.draft() else {
            return;
        };
        let ids_to_copy = self.menu_target_ids(&block_id);
        let sources: Vec<ProfileBlock> = draft
            .blocks
            .iter()
            .filter(|block| ids_to_copy.contains(&block.id))
            .cloned()
            .collect();
        self.insert_block_copies(&sources, cx);
    }

    fn copy_selection(&mut self) {
        if !self.is_editing() {
            return;
        }
        let selected = self.selected_blocks();
        if !selected.is_empty() {
            self.clipboard = selected;
        }
    }

    fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        if !self.is_editing() || self.clipboard.is_empty() {
            return;
        }
        let sources = self.clipboard.clone();
        let copies = self.insert_block_copies(&sources, cx);
        if !copies.is_empty() {
            self.clipboard = copies;
        }
    }

    fn duplicate_selection(&mut self, cx: &mut Context<Self>) {
        if !self.is_editing() {
            return;
        }
        let selected = self.selected_blocks();
        self.insert_block_copies(&selected, cx);
    }

    fn group_shortcut(&mut self, cx: &mut Context<Self>) {
        if self.is_editing() && self.selected_blocks().len() >= 2 {
            self.group_selection(cx);
        }
    }

    fn ungroup_shortcut(&mut self, cx: &mut Context<Self>) {
        if self.is_editing() && !self.selected_blocks().is_empty() {
            self.ungroup_selection(cx);
        }
    }

    fn nudge(&mut self, direction_x: f64, direction_y: f64, large: bool, cx: &mut Context<Self>) {
        let canvas = self.canvas_rect();
        if !self.is_editing() || self.selected_blocks().is_empty() || canvas.width <= 0.0 {
            return;
        }
        let step = if self.snap_to_grid {
            self.grid_step
        } else {
            let pixels = if large {
                NUDGE_PIXELS_LARGE
            } else {
                NUDGE_PIXELS
            };
            pixels / canvas.width * 100.0
        };
        let selected = self.selected_block_ids.clone();
        let Some(blocks) = self.draft().and_then(|draft| {
            nudge_blocks(
                &draft.blocks,
                &selected,
                direction_x * step,
                direction_y * step,
            )
        }) else {
            return;
        };
        self.set_blocks(cx, |_blocks| blocks);
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        self.history.undo();
        cx.notify();
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        self.history.redo();
        cx.notify();
    }

    pub fn discard(&mut self, profile: &UserProfile, cx: &mut Context<Self>) {
        self.history
            .set(draft_from_profile(profile), Instant::now());
        self.selected_block_ids.clear();
        cx.notify();
    }

    fn apply_saved(&mut self, saved: UserProfile, cx: &mut Context<Self>) {
        crate::components::profile::editor::utils::profile_editor::clear_preview_draft(cx);
        crate::stores::query_client::invalidate(
            &[crate::components::profile::editor::profile_version_history_panel::PROFILE_VERSIONS_QUERY_KEY],
            cx,
        );
        crate::stores::query_client::set_data(
            &profile_store::own_profile_key(),
            Some(saved.clone()),
            mutualzz_client::query::QueryOptions::default(),
            cx,
        );
        crate::stores::query_client::set_data(
            &profile_store::profile_key(&saved.user_id),
            mutualzz_client::ProfileFetch::Found(Box::new(saved)),
            mutualzz_client::query::QueryOptions::default(),
            cx,
        );
    }

    pub fn save(&mut self, profile: &UserProfile, cx: &mut Context<Self>) {
        let Some(draft) = self.history.present().cloned() else {
            return;
        };
        if let Some(message) = validate_draft_for_save(&draft) {
            crate::components::toast::show_error(message, cx);
            return;
        }
        let payload = save_payload(&draft, profile);
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.save_own_profile(&payload).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                match result {
                    Ok(saved) => {
                        state.history.reset(Some(draft_from_profile(&saved)));
                        state.apply_saved(saved, cx);
                        crate::components::toast::show_success(t("settings:profile.editor.profileSaved"), cx);
                    }
                    Err(error) => {
                        crate::components::toast::show_error(
                            crate::components::profile::editor::utils::profile_editor::api_error_message(
                                &error,
                                &t("settings:profile.editor.failedSaveProfile"),
                            ),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reset_to_empty(&mut self, profile: &UserProfile, cx: &mut Context<Self>) {
        let payload = save_payload(&empty_draft(), profile);
        self.resetting = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.save_own_profile(&payload).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.resetting = false;
                state.confirm = None;
                match result {
                    Ok(saved) => {
                        state.history.set(empty_draft(), Instant::now());
                        state.selected_block_ids.clear();
                        state.apply_saved(saved, cx);
                        crate::components::toast::show_success(
                            t("settings:profile.editor.resetSuccess"),
                            cx,
                        );
                    }
                    Err(error) => {
                        let message = error.to_string();
                        crate::components::toast::show_error(
                            if message.is_empty() {
                                t("settings:profile.editor.failedResetProfile")
                            } else {
                                message
                            },
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn profile_with_draft(profile: &UserProfile, draft: &ProfileDraft) -> UserProfile {
    let mut previewed = profile.clone();
    previewed.bio = Some(draft.bio.clone()).filter(|bio| !bio.is_empty());
    previewed.pronouns = Some(draft.pronouns.clone()).filter(|pronouns| !pronouns.is_empty());
    previewed.banner = draft.banner.clone();
    previewed.background_color = draft.background_color.clone();
    previewed.background_image = draft.background_image.clone();
    previewed.background_image_fit = draft.background_image_fit.clone();
    previewed.page_font_family = draft.page_font_family.clone();
    previewed.theme = draft.theme.clone();
    previewed.display_name_style = draft.display_name_style.clone();
    previewed.badge_settings = draft.badge_settings.clone();
    previewed.blocks = draft.blocks.clone();
    previewed
}

fn panel_paper(cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: paper::embossed(PANEL_ELEVATION_EMBOSSED, PANEL_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
}

fn toolbar_divider(cx: &App) -> AnyElement {
    divider(
        DividerProps {
            orientation: DividerOrientation::Vertical,
            ..DividerProps::default()
        },
        cx,
    )
    .h(px(TOOLBAR_DIVIDER_HEIGHT))
    .opacity(TOOLBAR_DIVIDER_OPACITY)
    .into_any_element()
}

fn toolbar_button(
    id: &'static str,
    tooltip: &str,
    icon: Icon,
    disabled: bool,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    mutualzz_ui::Tooltip::new(id, crate::components::tooltip::props(tooltip))
        .child(
            IconButton::new(
                SharedString::from(format!("{id}-button")),
                icon,
                IconButtonProps {
                    size: SizeValue::Size(ControlSize::Sm),
                    variant: if active {
                        Variant::Soft
                    } else {
                        Variant::Plain
                    },
                    color: if active {
                        Color::Primary.into()
                    } else {
                        icon_button::default_props(cx).color
                    },
                    disabled,
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
        .into_any_element()
}

fn toolbar(state: &Entity<ProfileEditorState>, cx: &App) -> AnyElement {
    let snapshot = state.read(cx);
    let theme = cx.theme();
    let editing = snapshot.view_mode == ViewMode::Edit;
    let show_zoom = snapshot.view_mode != ViewMode::Popout;
    let zoom = snapshot.zoom;
    let fit = snapshot.fit_zoom;
    let snap = snapshot.snap_to_grid;
    let grid_step = snapshot.grid_step;
    let panels_visible = snapshot.panels_visible;
    let view_mode = snapshot.view_mode;
    let handle = |change: fn(&mut ProfileEditorState)| {
        let state = state.clone();
        move |_window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| {
                change(state);
                cx.notify();
            });
        }
    };
    let undo_state = state.clone();
    let redo_state = state.clone();
    let primary_soft = mutualzz_ui_core::with_alpha(theme.colors.primary, SOFT_BACKGROUND_ALPHA);
    let neutral_soft = mutualzz_ui_core::with_alpha(theme.colors.neutral, SOFT_BACKGROUND_ALPHA);
    let primary = theme.colors.primary;
    panel_paper(cx)
        .id("profile-editor-toolbar")
        .transition_properties(&[gpui::TransitionProperty::Background], mutualzz_ui::QUICK_TRANSITION, gpui::css_ease)
        .flex_row()
        .flex_none()
        .items_center()
        .gap(mutualzz_ui_core::theme_spacing(0.5))
        .px(mutualzz_ui_core::theme_spacing(1.0))
        .py(mutualzz_ui_core::theme_spacing(0.5))
        .rounded(px(PANEL_RADIUS))
        .overflow_x_scroll()
        .when(editing, |bar| {
            bar.child(toolbar_button(
                "profile-editor-panels",
                &if panels_visible { t("settings:profile.inspector.zoom.hidePanels") } else { t("settings:profile.inspector.zoom.showPanels") },
                Icon::new(IconName::Sidebar).weight(if panels_visible {
                    Weight::Fill
                } else {
                    Weight::Regular
                }),
                false,
                false,
                handle(|state| state.panels_visible = !state.panels_visible),
                cx,
            ))
            .child(toolbar_divider(cx))
        })
        .child(toolbar_button(
            "profile-editor-undo",
            &t("settings:profile.editor.undo"),
            Icon::new(IconName::ArrowUUpLeft),
            !snapshot.history.can_undo(),
            false,
            move |_window, cx| undo_state.update(cx, |state, cx| state.undo(cx)),
            cx,
        ))
        .child(toolbar_button(
            "profile-editor-redo",
            &t("settings:profile.editor.redo"),
            Icon::new(IconName::ArrowUUpRight),
            !snapshot.history.can_redo(),
            false,
            move |_window, cx| redo_state.update(cx, |state, cx| state.redo(cx)),
            cx,
        ))
        .when(show_zoom, |bar| {
            bar.child(toolbar_divider(cx))
                .child(toolbar_button(
                    "profile-editor-zoom-out",
                    &t("settings:profile.inspector.zoom.zoomOut"),
                    Icon::new(IconName::MagnifyingGlassMinus),
                    zoom <= MIN_ZOOM + 0.001,
                    false,
                    handle(|state| state.zoom = clamp_zoom(state.zoom - ZOOM_STEP)),
                    cx,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_family(crate::components::markdown::markdown_renderer::MONOSPACE_FONT)
                        .min_w(px(ZOOM_LABEL_WIDTH))
                        .text_center()
                        .opacity(ZOOM_LABEL_OPACITY)
                        .child(format!("{}%", (zoom * 100.0).round())),
                )
                .child(toolbar_button(
                    "profile-editor-zoom-in",
                    &t("settings:profile.inspector.zoom.zoomIn"),
                    Icon::new(IconName::MagnifyingGlassPlus),
                    zoom >= MAX_ZOOM - 0.001,
                    false,
                    handle(|state| state.zoom = clamp_zoom(state.zoom + ZOOM_STEP)),
                    cx,
                ))
                .child(toolbar_button(
                    "profile-editor-zoom-fit",
                    &t("settings:profile.inspector.zoom.fitToEditor"),
                    Icon::new(IconName::ArrowsIn),
                    (zoom - fit).abs() < 0.01,
                    false,
                    handle(|state| state.zoom = state.fit_zoom),
                    cx,
                ))
        })
        .when(editing, |bar| {
            bar.child(toolbar_divider(cx))
                .child(toolbar_button(
                    "profile-editor-snap",
                    &t("settings:profile.blocks.snapToGrid"),
                    Icon::new(IconName::GridFour).weight(if snap {
                        Weight::Fill
                    } else {
                        Weight::Regular
                    }),
                    false,
                    snap,
                    handle(|state| state.snap_to_grid = !state.snap_to_grid),
                    cx,
                ))
                .when(snap, |bar| {
                    bar.child(div().flex().flex_row().gap(mutualzz_ui_core::theme_spacing(0.25)).children(
                        GRID_STEPS.iter().map(|step| {
                            let step = *step;
                            let selected = (grid_step - step).abs() < f64::EPSILON;
                            let step_state = state.clone();
                            let label = t_args("settings:profile.inspector.zoom.gridStep", &[("step", &step)]);
                            mutualzz_ui::Tooltip::new(
                                SharedString::from(format!("profile-editor-grid-{step}")),
                                crate::components::tooltip::props(label),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("profile-editor-grid-step-{step}")))
                                    .typography(TypographyLevel::BodyXs)
                                    .font_family(crate::components::markdown::markdown_renderer::MONOSPACE_FONT)
                                    .min_w(px(GRID_STEP_WIDTH))
                                    .text_center()
                                    .px(mutualzz_ui_core::theme_spacing(0.5))
                                    .py(mutualzz_ui_core::theme_spacing(0.25))
                                    .rounded(px(GRID_STEP_RADIUS))
                                    .cursor_pointer()
                                    .when(selected, |item| {
                                        item.font_weight(FontWeight::BOLD)
                                            .bg(primary_soft)
                                            .text_color(primary)
                                    })
                                    .when(!selected, |item| item.opacity(INACTIVE_GRID_OPACITY))
                                    .hover(move |item| item.opacity(1.0).bg(neutral_soft))
                                    .on_click(move |_event, _window, cx| {
                                        step_state.update(cx, |state, cx| {
                                            state.grid_step = step;
                                            cx.notify();
                                        });
                                    })
                                    .child(format!("{step}")),
                            )
                        }),
                    ))
                })
        })
        .child(
            div().ml_auto().pl(px(8.0)).flex_none().child(
                [
                    (ViewMode::Edit, t("settings:profile.editor.viewModes.edit")),
                    (ViewMode::Page, t("settings:profile.editor.viewModes.page")),
                    (ViewMode::Popout, t("settings:profile.editor.viewModes.popout")),
                ]
                .into_iter()
                .map(|(mode, label)| {
                    let mode_state = state.clone();
                    Button::new(
                        SharedString::from(format!("profile-editor-view-{label}")),
                        label,
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(ControlSize::Sm),
                            selected: view_mode == mode,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        mode_state.update(cx, |state, cx| {
                            state.view_mode = mode;
                            cx.notify();
                        });
                    })
                })
                .fold(
                    ButtonGroup::new(ButtonGroupProps {
                        color: Color::Neutral.into(),
                        ..ButtonGroupProps::default()
                    }),
                    |group, button| group.item(button),
                ),
            ),
        )
        .into_any_element()
}

fn rail(state: &Entity<ProfileEditorState>, cx: &App) -> AnyElement {
    let active = state.read(cx).left_panel;
    let theme = cx.theme();
    let items = [
        (
            LeftPanel::Add,
            t("settings:profile.inspector.rail.add"),
            t("settings:profile.inspector.rail.addShort"),
            IconName::Plus,
        ),
        (
            LeftPanel::Layers,
            t("settings:profile.inspector.rail.layers"),
            t("settings:profile.inspector.rail.layersShort"),
            IconName::Stack,
        ),
        (
            LeftPanel::Page,
            t("settings:profile.inspector.rail.page"),
            t("settings:profile.inspector.rail.pageShort"),
            IconName::SlidersHorizontal,
        ),
        (
            LeftPanel::History,
            t("settings:profile.inspector.rail.history"),
            t("settings:profile.inspector.rail.historyShort"),
            IconName::ClockCounterClockwise,
        ),
    ];
    panel_paper(cx)
        .flex_col()
        .flex_none()
        .h_full()
        .items_center()
        .gap(mutualzz_ui_core::theme_spacing(1.25))
        .px(mutualzz_ui_core::theme_spacing(0.5))
        .py(mutualzz_ui_core::theme_spacing(1.0))
        .rounded(px(PANEL_RADIUS))
        .children(items.map(|(panel, label, short_label, icon)| {
            let selected = active == Some(panel);
            let toggle_state = state.clone();
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("profile-editor-rail-{short_label}")),
                mutualzz_ui::TooltipProps {
                    placement: mutualzz_ui::TooltipPlacement::Right,
                    ..crate::components::tooltip::props(label)
                },
            )
            .child(
                div()
                    .id(SharedString::from(format!(
                        "profile-editor-rail-item-{short_label}"
                    )))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(mutualzz_ui_core::theme_spacing(0.25))
                    .cursor_pointer()
                    .on_click(move |_event, _window, cx| {
                        toggle_state.update(cx, |state, cx| {
                            state.left_panel = if state.left_panel == Some(panel) {
                                None
                            } else {
                                Some(panel)
                            };
                            cx.notify();
                        });
                    })
                    .child(IconButton::new(
                        SharedString::from(format!("profile-editor-rail-icon-{short_label}")),
                        Icon::new(icon),
                        IconButtonProps {
                            size: SizeValue::Size(ControlSize::Md),
                            variant: if selected {
                                Variant::Soft
                            } else {
                                Variant::Plain
                            },
                            color: if selected {
                                Color::Primary.into()
                            } else {
                                icon_button::default_props(cx).color
                            },
                            ..icon_button::default_props(cx)
                        },
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_size(px(RAIL_LABEL_SIZE))
                            .font_weight(if selected {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if selected {
                                theme.typography.colors.primary
                            } else {
                                theme.typography.colors.muted
                            })
                            .child(short_label),
                    ),
            )
        }))
        .into_any_element()
}

fn side_panel(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    content: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    panel_paper(cx)
        .id(SharedString::from(format!("profile-editor-panel-{title}")))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .flex_col()
        .flex_none()
        .w(px(SIDE_PANEL_WIDTH))
        .min_w(px(SIDE_PANEL_WIDTH))
        .h_full()
        .gap(mutualzz_ui_core::theme_spacing(1.5))
        .p(mutualzz_ui_core::theme_spacing(1.5))
        .rounded(px(PANEL_RADIUS))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(mutualzz_ui_core::theme_spacing(1.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(mutualzz_ui_core::theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::TitleSm)
                                .font_weight(FontWeight::BOLD)
                                .child(title.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(theme.typography.colors.muted)
                                .line_height(gpui::relative(1.4))
                                .child(description),
                        ),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("profile-editor-panel-close-{title}")),
                        Icon::new(IconName::X),
                        IconButtonProps {
                            size: SizeValue::Size(ControlSize::Sm),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(move |_event, window, cx| on_close(window, cx)),
                ),
        )
        .child(content)
        .into_any_element()
}

pub(crate) fn palette_icon(kind: ProfileBlockKind) -> IconName {
    match kind {
        ProfileBlockKind::Header => IconName::UserCircle,
        ProfileBlockKind::Text => IconName::TextAa,
        ProfileBlockKind::Quote => IconName::Quotes,
        ProfileBlockKind::Image => IconName::Image,
        ProfileBlockKind::Gallery => IconName::Images,
        ProfileBlockKind::Sticker => IconName::Sticker,
        ProfileBlockKind::Countdown => IconName::Timer,
        ProfileBlockKind::Music => IconName::MusicNotes,
        ProfileBlockKind::NowPlaying => IconName::Headphones,
        ProfileBlockKind::Embed => IconName::PlayCircle,
        ProfileBlockKind::Links => IconName::Link,
        ProfileBlockKind::Connections => IconName::LinkSimple,
        ProfileBlockKind::Activity => IconName::Pulse,
        ProfileBlockKind::Roles => IconName::ShieldCheck,
        ProfileBlockKind::Mutual => IconName::UsersThree,
        ProfileBlockKind::Divider => IconName::Minus,
        ProfileBlockKind::Draw => IconName::PencilSimple,
    }
}

fn palette(state: &Entity<ProfileEditorState>, cx: &App) -> AnyElement {
    let dragging_kind = state
        .read(cx)
        .palette_drag
        .as_ref()
        .filter(|drag| drag.active)
        .map(|drag| drag.kind);
    let capturing = state.read(cx).palette_drag.is_some();
    let move_state = state.clone();
    let up_state = state.clone();
    let rows = PALETTE_BLOCKS.chunks(PALETTE_COLUMNS).map(|row| {
        div()
            .flex()
            .flex_row()
            .gap(px(PALETTE_GAP))
            .children(row.iter().map(|(kind, label)| {
                let kind = *kind;
                let add_state = state.clone();
                let press_state = state.clone();
                let item_bounds = Rc::new(Cell::new(None));
                let prepaint_bounds = item_bounds.clone();
                let dragging = dragging_kind == Some(kind);
                div()
                    .flex_1()
                    .min_w_0()
                    .on_children_prepainted(move |children_bounds, _window, _cx| {
                        prepaint_bounds.set(children_bounds.first().copied());
                    })
                    .child(
                        mutualzz_ui::Tooltip::new(
                            SharedString::from(format!("profile-palette-tip-{label}")),
                            mutualzz_ui::TooltipProps {
                                placement: mutualzz_ui::TooltipPlacement::Right,
                                ..crate::components::tooltip::props(t_args(
                                    "settings:profile.blocks.dragHint",
                                    &[("label", &t(label))],
                                ))
                            },
                        )
                        .child(
                            paper(
                                PaperProps {
                                    variant: PaperVariant::Soft,
                                    ..paper::default_props()
                                },
                                cx,
                            )
                            .id(SharedString::from(format!("profile-palette-{label}")))
                            .transition_properties(
                                &[gpui::TransitionProperty::Background],
                                mutualzz_ui::QUICK_TRANSITION,
                                gpui::css_ease,
                            )
                            .flex_col()
                            .items_center()
                            .gap(mutualzz_ui_core::theme_spacing(0.5))
                            .p(mutualzz_ui_core::theme_spacing(1.0))
                            .rounded(px(PALETTE_ITEM_RADIUS))
                            .cursor_grab()
                            .when(dragging, |item| item.opacity(PALETTE_DRAGGING_OPACITY))
                            .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                                let Some(bounds) = item_bounds.get() else {
                                    return;
                                };
                                let press = event.position;
                                press_state.update(cx, |state, cx| {
                                    state.palette_drag = Some(PaletteDrag {
                                        kind,
                                        press,
                                        item_bounds: bounds,
                                        current: press,
                                        active: false,
                                    });
                                    cx.notify();
                                });
                            })
                            .on_click(move |event, _window, cx| {
                                if event.click_count() >= 2 {
                                    add_state
                                        .update(cx, |state, cx| state.add_block(kind, None, cx));
                                }
                            })
                            .child(Icon::new(palette_icon(kind)).weight(Weight::Fill))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .max_w_full()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(t(label)),
                            ),
                        ),
                    )
            }))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(PALETTE_GAP))
        .children(rows)
        .when(capturing, |palette| {
            palette.child(
                gpui::canvas(
                    |_bounds, _window, _cx| {},
                    move |_bounds, (), window, _cx| {
                        let move_state = move_state.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            move_state.update(cx, |state, cx| {
                                state.palette_drag_move(event.position);
                                cx.notify();
                            });
                        });
                        let up_state = up_state.clone();
                        window.on_mouse_event(move |_event: &MouseUpEvent, phase, _window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            up_state.update(cx, |state, cx| {
                                state.palette_drag_end(cx);
                                cx.notify();
                            });
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
        })
        .into_any_element()
}

pub type PopoutBuilder = Rc<dyn Fn(&UserProfile, &mut Window, &mut App) -> AnyElement>;

pub struct ProfileEditorProps {
    pub state: Entity<ProfileEditorState>,
    pub owner: User,
    pub popout: PopoutBuilder,
}

pub fn profile_editor_page(
    props: ProfileEditorProps,
    client_state: &Entity<mutualzz_client::ClientState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ProfileEditorProps {
        state,
        owner,
        popout,
    } = props;
    let profile = match profile_store::read(cx).own_profile() {
        Some(profile) => profile.clone().unwrap_or_else(|| UserProfile {
            user_id: owner.id.clone(),
            ..UserProfile::default()
        }),
        None => return crate::components::brand_loader::loading(window, cx),
    };
    let owned_client_state = client_state.clone();
    let preview =
        crate::components::profile::editor::utils::profile_editor::preview_draft(&owner.id, cx);
    state.update(cx, |state, cx| {
        state.sync_profile(&profile, preview);
        state.sync_draft_music(&profile, cx);
        if state.client_state.is_none() {
            state.client_state = Some(owned_client_state);
        }
    });
    let Some(draft) = state.read(cx).draft().cloned() else {
        return crate::components::brand_loader::loading(window, cx);
    };
    let snapshot = state.read(cx);
    let view_mode = snapshot.view_mode;
    let show_panels = snapshot.panels_visible && view_mode == ViewMode::Edit;
    let left_panel = snapshot.left_panel;
    let zoom = snapshot.zoom;
    let viewport = snapshot.viewport;
    let opened_at = snapshot.opened_at;
    let focus_handle = snapshot.focus_handle.clone();
    let mut previewed = profile_with_draft(&profile, &draft);
    if let Some(display_blocks) = state.read(cx).canvas.display_blocks.clone() {
        previewed.blocks = display_blocks;
    }
    let rest = state.read(cx).rest.clone();
    let status = client_state
        .read(cx)
        .presences
        .get(&owner.id)
        .map(|presence| presence.status.clone())
        .unwrap_or_else(|| "offline".to_owned());
    let viewport_content = match view_mode {
        ViewMode::Popout => div()
            .id("profile-editor-popout-preview")
            .flex()
            .size_full()
            .p(mutualzz_ui_core::theme_spacing(2.0))
            .overflow_y_scroll()
            .child(div().m_auto().child(popout(&previewed, window, cx)))
            .into_any_element(),
        ViewMode::Edit | ViewMode::Page => {
            let measure_state = state.clone();
            profile_canvas(
                CanvasInput {
                    editor: (view_mode == ViewMode::Edit).then(|| {
                        crate::components::profile::editor::profile_editor_canvas::editor_canvas(
                            &state,
                        )
                    }),
                    viewport,
                    opened_at,
                    zoom: Some(zoom),
                    on_viewport_measured: Rc::new(move |size, cx| {
                        measure_state.update(cx, |state, cx| state.set_viewport(size, cx));
                    }),
                    client_state,
                    profile: &previewed,
                    owner: &owner,
                    status: &status,
                    rest: &rest,
                },
                window,
                cx,
            )
        }
    };
    if state.read(cx).selected_block_ids.is_empty()
        && state.read(cx).block_tab != BlockPanelTab::default()
    {
        state.update(cx, |state, _cx| state.block_tab = BlockPanelTab::default());
    }
    let selected_count = state.read(cx).selected_block_ids.len();
    let block_panel = (show_panels && selected_count > 0).then(|| {
        let title: SharedString = if selected_count > 1 {
            t_args(
                "settings:profile.inspector.arrange.selectedCount",
                &[("count", &selected_count)],
            )
            .into()
        } else {
            state
                .read(cx)
                .selected_block()
                .map(|block| {
                    let kind = ProfileBlockKind::from_type_name(block.content.type_name());
                    PALETTE_BLOCKS
                        .iter()
                        .find(|(palette_kind, _)| Some(*palette_kind) == kind)
                        .map_or_else(
                            || SharedString::from(block.content.type_name().to_owned()),
                            |(_, label)| SharedString::from(t(label)),
                        )
                })
                .unwrap_or_else(|| t("settings:profile.inspector.selectedBlock").into())
        };
        let description = if selected_count > 1 {
            t("settings:profile.inspector.rail.multipleHint")
        } else {
            t("settings:profile.inspector.rail.blockHint")
        };
        let deselect_state = state.clone();
        div()
            .absolute()
            .top(px(8.0))
            .right(px(8.0))
            .bottom(px(8.0))
            .occlude()
            .child(side_panel(
                title,
                description,
                move |_window, cx| {
                    deselect_state.update(cx, |state, cx| {
                        state.selected_block_ids.clear();
                        cx.notify();
                    });
                },
                profile_block_inspector(&state, cx),
                cx,
            ))
    });
    if crate::nothing_focused(window, cx) {
        window.focus(&focus_handle, cx);
    }
    let picker_modal =
        crate::components::profile::editor::profile_picker_modal::profile_picker_modal(
            &state, window, cx,
        );
    let viewport_bounds = state.read(cx).viewport_bounds.clone();
    let drop_over = state.read(cx).palette_drag_over();
    let close_state = state.clone();
    let close_layers_state = state.clone();
    let close_page_state = state.clone();
    let close_history_state = state.clone();
    let history_panel = (show_panels && left_panel == Some(LeftPanel::History)).then(|| {
        crate::components::profile::editor::profile_version_history_panel::ensure_profile_versions(
            &state, cx,
        );
        crate::components::profile::editor::profile_version_history_panel::profile_version_history_panel(
            &state, window, cx,
        )
    });
    if left_panel != Some(LeftPanel::History) && state.read(cx).pending_delete_version.is_some() {
        state.update(cx, |state, _cx| state.pending_delete_version = None);
    }
    if left_panel != Some(LeftPanel::Page) && state.read(cx).page_tab != Default::default() {
        state.update(cx, |state, _cx| state.page_tab = Default::default());
    }
    let page_breakpoint =
        mutualzz_ui_core::breakpoint_for_width(f32::from(window.viewport_size().width));
    let block_menu = state.read(cx).block_menu.clone();
    let action_state = state.clone();
    let guard_handle = focus_handle.clone();
    let shortcut =
        move |handler: fn(&mut ProfileEditorState, bool, &mut Context<ProfileEditorState>)| {
            let state = action_state.clone();
            let guard = guard_handle.clone();
            move |window: &mut Window, cx: &mut App| {
                if !guard.is_focused(window) {
                    return;
                }
                let large = window.modifiers().shift;
                state.update(cx, |state, cx| handler(state, large, cx));
            }
        };
    let undo_shortcut = shortcut(|state, _large, cx| state.undo(cx));
    let redo_shortcut = shortcut(|state, _large, cx| state.redo(cx));
    let delete_shortcut = shortcut(|state, _large, cx| state.delete_selection(cx));
    let copy_shortcut = shortcut(|state, _large, _cx| state.copy_selection());
    let paste_shortcut = shortcut(|state, _large, cx| state.paste_clipboard(cx));
    let duplicate_shortcut = shortcut(|state, _large, cx| state.duplicate_selection(cx));
    let group_shortcut = shortcut(|state, _large, cx| state.group_shortcut(cx));
    let ungroup_shortcut = shortcut(|state, _large, cx| state.ungroup_shortcut(cx));
    let nudge_left = shortcut(|state, large, cx| state.nudge(-1.0, 0.0, large, cx));
    let nudge_right = shortcut(|state, large, cx| state.nudge(1.0, 0.0, large, cx));
    let nudge_up = shortcut(|state, large, cx| state.nudge(0.0, -1.0, large, cx));
    let nudge_down = shortcut(|state, large, cx| state.nudge(0.0, 1.0, large, cx));
    div()
        .key_context(KEY_CONTEXT)
        .track_focus(&focus_handle)
        .on_action(move |_: &UndoEdit, window, cx| undo_shortcut(window, cx))
        .on_action(move |_: &RedoEdit, window, cx| redo_shortcut(window, cx))
        .on_action(move |_: &DeleteSelection, window, cx| delete_shortcut(window, cx))
        .on_action(move |_: &CopyBlocks, window, cx| copy_shortcut(window, cx))
        .on_action(move |_: &PasteBlocks, window, cx| paste_shortcut(window, cx))
        .on_action(move |_: &DuplicateBlocks, window, cx| duplicate_shortcut(window, cx))
        .on_action(move |_: &GroupBlocks, window, cx| group_shortcut(window, cx))
        .on_action(move |_: &UngroupBlocks, window, cx| ungroup_shortcut(window, cx))
        .on_action(move |_: &NudgeLeft, window, cx| nudge_left(window, cx))
        .on_action(move |_: &NudgeRight, window, cx| nudge_right(window, cx))
        .on_action(move |_: &NudgeUp, window, cx| nudge_up(window, cx))
        .on_action(move |_: &NudgeDown, window, cx| nudge_down(window, cx))
        .child(block_menu)
        .children(picker_modal)
        .flex()
        .flex_row()
        .gap(mutualzz_ui_core::theme_spacing(1.0))
        .p(mutualzz_ui_core::theme_spacing(1.0))
        .size_full()
        .min_w_0()
        .min_h_0()
        .when(show_panels, |page| page.child(rail(&state, cx)))
        .when(show_panels && left_panel == Some(LeftPanel::Add), |page| {
            page.child(side_panel(
                t("settings:profile.inspector.rail.add"),
                t("settings:profile.inspector.rail.addHint"),
                move |_window, cx| {
                    close_state.update(cx, |state, cx| {
                        state.left_panel = None;
                        cx.notify();
                    });
                },
                palette(&state, cx),
                cx,
            ))
        })
        .when_some(history_panel, |page, history_panel| {
            page.child(side_panel(
                t("settings:profile.inspector.rail.history"),
                t("settings:profile.inspector.rail.historyHint"),
                move |_window, cx| {
                    close_history_state.update(cx, |state, cx| {
                        state.left_panel = None;
                        cx.notify();
                    });
                },
                history_panel,
                cx,
            ))
        })
        .when(show_panels && left_panel == Some(LeftPanel::Page), |page| {
            page.child(side_panel(
                t("settings:profile.inspector.rail.page"),
                t("settings:profile.inspector.rail.pageHint"),
                move |_window, cx| {
                    close_page_state.update(cx, |state, cx| {
                        state.left_panel = None;
                        cx.notify();
                    });
                },
                crate::components::profile::editor::profile_page_inspector::profile_page_inspector(
                    &state,
                    page_breakpoint,
                    cx,
                ),
                cx,
            ))
        })
        .when(
            show_panels && left_panel == Some(LeftPanel::Layers),
            |page| {
                page.child(side_panel(
                    t("settings:profile.inspector.rail.layers"),
                    t("settings:profile.inspector.rail.layersHint"),
                    move |_window, cx| {
                        close_layers_state.update(cx, |state, cx| {
                            state.left_panel = None;
                            cx.notify();
                        });
                    },
                    profile_layers_panel(&state, cx),
                    cx,
                ))
            },
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(mutualzz_ui_core::theme_spacing(1.0))
                .flex_1()
                .h_full()
                .min_w_0()
                .min_h_0()
                .child(toolbar(&state, cx))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_hidden()
                        .on_children_prepainted(move |children_bounds, _window, _cx| {
                            viewport_bounds.set(children_bounds.first().copied());
                        })
                        .child(viewport_content)
                        .children(block_panel)
                        .when(drop_over, |viewport| {
                            viewport.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .border(px(DROP_OUTLINE_WIDTH))
                                    .border_dashed()
                                    .border_color(gpui::rgba(0x6366f1cc))
                                    .rounded(px(DROP_OUTLINE_RADIUS)),
                            )
                        }),
                ),
        )
        .into_any_element()
}
