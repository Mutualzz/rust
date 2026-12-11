use std::time::{Duration, Instant};

use mutualzz_protocol::{
    ApiCosmetic, CosmeticAnimation, CosmeticAnimationType, CosmeticFillLayer, CosmeticGlowLayer,
    CosmeticImageLayer, CosmeticKind, CosmeticLayer, CosmeticLayerType, CosmeticOrbitLayer,
    CosmeticRingLayer, CosmeticRingStyle, CosmeticShimmerLayer, CosmeticSparklesLayer,
    CosmeticSpec, EquippedCosmetics,
};

const HISTORY_LIMIT: usize = 100;
const HISTORY_COALESCE: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CosmeticCreatorPage {
    Yours,
    New,
    Library,
    Details,
    Layers,
}

impl CosmeticCreatorPage {
    pub const ALL: [Self; 5] = [
        Self::Yours,
        Self::New,
        Self::Library,
        Self::Details,
        Self::Layers,
    ];

    pub fn value(self) -> &'static str {
        match self {
            Self::Yours => "yours",
            Self::New => "new",
            Self::Library => "library",
            Self::Details => "details",
            Self::Layers => "layers",
        }
    }

    pub fn label_key(self) -> String {
        format!("settings:cosmeticCreator.pages.{}", self.value())
    }
}

pub const ADDABLE_COSMETIC_LAYER_TYPES: [CosmeticLayerType; 6] = [
    CosmeticLayerType::Ring,
    CosmeticLayerType::Glow,
    CosmeticLayerType::Fill,
    CosmeticLayerType::Sparkles,
    CosmeticLayerType::Orbit,
    CosmeticLayerType::Shimmer,
];

#[derive(Debug, Clone, PartialEq)]
pub struct CosmeticDraft {
    pub id: Option<String>,
    pub kind: CosmeticKind,
    pub name: String,
    pub description: String,
    pub spec: CosmeticSpec,
}

#[derive(Debug, Clone, Default)]
pub struct DraftChanges {
    pub name: Option<String>,
    pub description: Option<String>,
    pub spec: Option<CosmeticSpec>,
}

fn animation(kind: CosmeticAnimationType, duration_ms: u32) -> Option<CosmeticAnimation> {
    Some(CosmeticAnimation { kind, duration_ms })
}

fn default_stops() -> Vec<String> {
    vec!["#8b5cf6".to_owned(), "#22d3ee".to_owned()]
}

pub fn create_default_layer(layer_type: CosmeticLayerType) -> CosmeticLayer {
    match layer_type {
        CosmeticLayerType::Ring => CosmeticLayer::Ring(CosmeticRingLayer {
            stops: default_stops(),
            thickness: 0.08,
            style: None,
            dashes: None,
            offset: None,
            animation: None,
        }),
        CosmeticLayerType::Fill => CosmeticLayer::Fill(CosmeticFillLayer {
            stops: default_stops(),
            angle: Some(90.0),
            animation: None,
        }),
        CosmeticLayerType::Sparkles => CosmeticLayer::Sparkles(CosmeticSparklesLayer {
            color: "#ffffff".to_owned(),
            count: 10,
            size: 0.08,
            seed: Some(1),
            animation: animation(CosmeticAnimationType::Twinkle, 2000),
        }),
        CosmeticLayerType::Orbit => CosmeticLayer::Orbit(CosmeticOrbitLayer {
            color: "#22d3ee".to_owned(),
            count: 3,
            size: 0.08,
            offset: Some(0.06),
            animation: animation(CosmeticAnimationType::Rotate, 6000),
        }),
        CosmeticLayerType::Shimmer => CosmeticLayer::Shimmer(CosmeticShimmerLayer {
            color: "#ffffff".to_owned(),
            width: 0.2,
            angle: Some(20.0),
            duration_ms: 3000,
        }),
        CosmeticLayerType::Glow | CosmeticLayerType::Image => {
            CosmeticLayer::Glow(CosmeticGlowLayer {
                color: "#8b5cf6".to_owned(),
                blur: 0.15,
                animation: None,
            })
        }
    }
}

pub fn create_default_spec(kind: CosmeticKind) -> CosmeticSpec {
    let layers = match kind {
        CosmeticKind::ProfileEffect => Vec::new(),
        CosmeticKind::Nameplate => vec![create_default_layer(CosmeticLayerType::Fill)],
        _ => vec![create_default_layer(CosmeticLayerType::Ring)],
    };
    CosmeticSpec {
        layers,
        card_radius: None,
        show_on_profile_page: None,
    }
}

fn create_draft(kind: CosmeticKind) -> CosmeticDraft {
    CosmeticDraft {
        id: None,
        kind,
        name: String::new(),
        description: String::new(),
        spec: create_default_spec(kind),
    }
}

fn draft_from_cosmetic(cosmetic: &ApiCosmetic) -> CosmeticDraft {
    CosmeticDraft {
        id: Some(cosmetic.id.clone()),
        kind: cosmetic.kind,
        name: cosmetic.name.clone(),
        description: cosmetic.description.clone().unwrap_or_default(),
        spec: cosmetic.spec.clone(),
    }
}

#[derive(Debug)]
pub struct CosmeticCreatorState {
    pub values: CosmeticDraft,
    baseline: CosmeticDraft,
    pub current_page: CosmeticCreatorPage,
    pub panel_open: bool,
    pub selected_layer_index: Option<usize>,
    pub space_id: Option<String>,
    pub errors: Vec<(String, String)>,
    pub library_preview: Option<ApiCosmetic>,
    past: Vec<CosmeticDraft>,
    future: Vec<CosmeticDraft>,
    last_change_at: Option<Instant>,
}

impl Default for CosmeticCreatorState {
    fn default() -> Self {
        let values = create_draft(CosmeticKind::Decoration);
        Self {
            baseline: values.clone(),
            values,
            current_page: CosmeticCreatorPage::Yours,
            panel_open: true,
            selected_layer_index: Some(0),
            space_id: None,
            errors: Vec::new(),
            library_preview: None,
            past: Vec::new(),
            future: Vec::new(),
            last_change_at: None,
        }
    }
}

impl CosmeticCreatorState {
    pub fn is_dirty(&self) -> bool {
        self.values != self.baseline
    }

    pub fn name_empty(&self) -> bool {
        self.values.name.trim().is_empty()
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn error(&self, field: &str) -> Option<&str> {
        self.errors
            .iter()
            .find(|(error_field, _)| error_field == field)
            .map(|(_, message)| message.as_str())
    }

    pub fn showing_library_preview(&self) -> bool {
        self.panel_open
            && self.current_page == CosmeticCreatorPage::Library
            && self.library_preview.is_some()
    }

    pub fn preview_spec(&self) -> &CosmeticSpec {
        match &self.library_preview {
            Some(cosmetic) if self.showing_library_preview() => &cosmetic.spec,
            _ => &self.values.spec,
        }
    }

    pub fn preview_library_cosmetic(&mut self, cosmetic: Option<ApiCosmetic>) {
        self.library_preview = cosmetic;
    }

    pub fn set_kind(&mut self, kind: CosmeticKind) {
        if self.values.kind == kind {
            return;
        }
        self.apply_loaded(create_draft(kind));
    }

    pub fn selected_layer(&self) -> Option<&CosmeticLayer> {
        self.selected_layer_index
            .and_then(|index| self.values.spec.layers.get(index))
    }

    pub fn set_errors(&mut self, errors: Vec<(String, String)>) {
        self.errors = errors;
    }

    pub fn toggle_page(&mut self, page: CosmeticCreatorPage) {
        if self.panel_open && self.current_page == page {
            self.panel_open = false;
        } else {
            self.current_page = page;
            self.panel_open = true;
        }
        self.drop_hidden_library_preview();
    }

    pub fn close_panel(&mut self) {
        self.panel_open = false;
        self.drop_hidden_library_preview();
    }

    fn drop_hidden_library_preview(&mut self) {
        if !(self.panel_open && self.current_page == CosmeticCreatorPage::Library) {
            self.library_preview = None;
        }
    }

    pub fn set_values(&mut self, changes: DraftChanges) {
        self.record_history(Instant::now());
        if let Some(name) = changes.name {
            self.values.name = name;
        }
        if let Some(description) = changes.description {
            self.values.description = description;
        }
        if let Some(spec) = changes.spec {
            self.values.spec = spec;
        }
        self.errors.clear();
    }

    pub fn set_card_radius(&mut self, card_radius: Option<f32>) {
        let spec = CosmeticSpec {
            card_radius,
            ..self.values.spec.clone()
        };
        self.set_spec(spec);
    }

    pub fn set_show_on_profile_page(&mut self, show_on_profile_page: bool) {
        let spec = CosmeticSpec {
            show_on_profile_page: show_on_profile_page.then_some(true),
            ..self.values.spec.clone()
        };
        self.set_spec(spec);
    }

    fn set_spec(&mut self, spec: CosmeticSpec) {
        self.set_values(DraftChanges {
            spec: Some(spec),
            ..DraftChanges::default()
        });
    }

    fn set_layers(&mut self, layers: Vec<CosmeticLayer>) {
        let spec = CosmeticSpec {
            layers,
            ..self.values.spec.clone()
        };
        self.set_spec(spec);
    }

    pub fn add_layer(&mut self, layer_type: CosmeticLayerType) {
        self.push_layer(create_default_layer(layer_type));
    }

    pub fn add_image_layer(&mut self, asset_id: String) {
        self.push_layer(CosmeticLayer::Image(CosmeticImageLayer { asset_id }));
    }

    fn push_layer(&mut self, layer: CosmeticLayer) {
        let mut layers = self.values.spec.layers.clone();
        layers.push(layer);
        self.set_layers(layers);
        self.selected_layer_index = Some(self.values.spec.layers.len() - 1);
    }

    pub fn update_layer(&mut self, index: usize, layer: CosmeticLayer) {
        let mut layers = self.values.spec.layers.clone();
        if let Some(current) = layers.get_mut(index) {
            *current = layer;
        }
        self.set_layers(layers);
    }

    pub fn remove_layer(&mut self, index: usize) {
        let mut layers = self.values.spec.layers.clone();
        if index < layers.len() {
            layers.remove(index);
        }
        let remaining = layers.len();
        self.set_layers(layers);
        self.selected_layer_index = (remaining > 0).then(|| index.min(remaining - 1));
    }

    pub fn move_layer(&mut self, index: usize, direction: isize) {
        let layer_count = self.values.spec.layers.len();
        let Some(target) = index
            .checked_add_signed(direction)
            .filter(|target| index < layer_count && *target < layer_count)
        else {
            return;
        };
        let mut layers = self.values.spec.layers.clone();
        layers.swap(index, target);
        self.set_layers(layers);
        self.selected_layer_index = Some(target);
    }

    pub fn reorder_layer(&mut self, from_index: usize, to_index: usize) {
        let layer_count = self.values.spec.layers.len();
        if from_index == to_index || from_index >= layer_count || to_index >= layer_count {
            return;
        }
        let selected = self.selected_layer_index;
        let mut layers = self.values.spec.layers.clone();
        let moved_layer = layers.remove(from_index);
        layers.insert(to_index, moved_layer);
        self.set_layers(layers);
        self.selected_layer_index = selected.map(|selected| {
            if selected == from_index {
                to_index
            } else if from_index < selected && selected <= to_index {
                selected - 1
            } else if to_index <= selected && selected < from_index {
                selected + 1
            } else {
                selected
            }
        });
    }

    pub fn select_layer(&mut self, index: Option<usize>) {
        self.selected_layer_index = index;
    }

    pub fn start_new(&mut self, kind: CosmeticKind, template: Option<(String, CosmeticSpec)>) {
        let mut draft = create_draft(kind);
        if let Some((name, spec)) = template {
            draft.name = name;
            draft.spec = spec;
        }
        self.apply_loaded(draft);
        self.baseline = create_draft(kind);
        self.current_page = CosmeticCreatorPage::Details;
        self.panel_open = true;
    }

    pub fn load(&mut self, cosmetic: &ApiCosmetic) {
        self.apply_loaded(draft_from_cosmetic(cosmetic));
    }

    pub fn mark_saved(&mut self, cosmetic: &ApiCosmetic) {
        self.values.id = Some(cosmetic.id.clone());
        self.baseline = self.values.clone();
    }

    pub fn reset_to_baseline(&mut self) {
        self.record_history(Instant::now());
        self.values = self.baseline.clone();
        self.errors.clear();
    }

    pub fn undo(&mut self) {
        let Some(previous_values) = self.past.pop() else {
            return;
        };
        let current = std::mem::replace(&mut self.values, previous_values);
        self.future.insert(0, current);
        self.after_restore();
    }

    pub fn redo(&mut self) {
        if self.future.is_empty() {
            return;
        }
        let next_values = self.future.remove(0);
        let current = std::mem::replace(&mut self.values, next_values);
        self.past.push(current);
        self.after_restore();
    }

    fn apply_loaded(&mut self, draft: CosmeticDraft) {
        self.library_preview = None;
        self.selected_layer_index = (!draft.spec.layers.is_empty()).then_some(0);
        self.baseline = draft.clone();
        self.values = draft;
        self.errors.clear();
        self.past.clear();
        self.future.clear();
        self.last_change_at = None;
    }

    fn after_restore(&mut self) {
        self.last_change_at = None;
        self.errors.clear();
        let layer_count = self.values.spec.layers.len();
        if self
            .selected_layer_index
            .is_some_and(|selected| selected >= layer_count)
        {
            self.selected_layer_index = layer_count.checked_sub(1);
        }
    }

    fn record_history(&mut self, now: Instant) {
        let coalesced = self
            .last_change_at
            .is_some_and(|last| now.saturating_duration_since(last) < HISTORY_COALESCE);
        if !coalesced {
            self.past.push(self.values.clone());
            if self.past.len() > HISTORY_LIMIT {
                let overflow = self.past.len() - HISTORY_LIMIT;
                self.past.drain(..overflow);
            }
        }
        self.future.clear();
        self.last_change_at = Some(now);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EquippedState {
    pub effective_id: Option<String>,
    pub using_main: bool,
    pub none_here: bool,
}

pub fn equipped_state(
    kind: CosmeticKind,
    user_cosmetics: Option<&EquippedCosmetics>,
    member_cosmetics: Option<&EquippedCosmetics>,
) -> EquippedState {
    let main_id = user_cosmetics
        .and_then(|cosmetics| cosmetics.get(&kind))
        .cloned()
        .flatten();
    match member_cosmetics.and_then(|cosmetics| cosmetics.get(&kind)) {
        Some(override_id) => EquippedState {
            effective_id: override_id.clone(),
            using_main: false,
            none_here: override_id.is_none(),
        },
        None => EquippedState {
            effective_id: main_id,
            using_main: true,
            none_here: false,
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CosmeticTemplate {
    pub key: &'static str,
    pub kind: CosmeticKind,
    pub spec: CosmeticSpec,
}

const PRIDE_FLAGS: [(&str, &[&str]); 14] = [
    (
        "rainbow",
        &[
            "#E40303", "#FF8C00", "#FFED00", "#008026", "#004CFF", "#732982",
        ],
    ),
    (
        "philadelphia",
        &[
            "#000000", "#784F17", "#E40303", "#FF8C00", "#FFED00", "#008026", "#004CFF", "#732982",
        ],
    ),
    (
        "transgender",
        &["#5BCEFA", "#F5A9B8", "#FFFFFF", "#F5A9B8", "#5BCEFA"],
    ),
    (
        "bisexual",
        &["#D60270", "#D60270", "#9B4F96", "#0038A8", "#0038A8"],
    ),
    ("pansexual", &["#FF218C", "#FFD800", "#21B1FF"]),
    ("nonbinary", &["#FCF434", "#FFFFFF", "#9C59D1", "#2C2C2C"]),
    (
        "lesbian",
        &[
            "#D52D00", "#EF7627", "#FF9A56", "#FFFFFF", "#D162A4", "#B55690", "#A30262",
        ],
    ),
    ("asexual", &["#000000", "#A3A3A3", "#FFFFFF", "#800080"]),
    (
        "aromantic",
        &["#3DA542", "#A7D379", "#FFFFFF", "#A9A9A9", "#000000"],
    ),
    (
        "aroace",
        &["#E28C00", "#ECCD00", "#FFFFFF", "#62AEDC", "#203856"],
    ),
    (
        "genderfluid",
        &["#FF76A4", "#FFFFFF", "#C011D7", "#000000", "#2F3CBE"],
    ),
    (
        "agender",
        &[
            "#000000", "#BCC4C7", "#FFFFFF", "#B7F684", "#FFFFFF", "#BCC4C7", "#000000",
        ],
    ),
    ("genderqueer", &["#B57EDC", "#FFFFFF", "#4A8123"]),
    ("intersex", &["#FFD800", "#7902AA", "#FFD800"]),
];

fn owned_stops(stops: &[&str]) -> Vec<String> {
    stops.iter().map(|stop| (*stop).to_owned()).collect()
}

fn smooth_ring(stops: Vec<String>, thickness: f32, offset: Option<f32>) -> CosmeticLayer {
    CosmeticLayer::Ring(CosmeticRingLayer {
        stops,
        thickness,
        style: Some(CosmeticRingStyle::Smooth),
        dashes: None,
        offset,
        animation: None,
    })
}

fn spec_of(layers: Vec<CosmeticLayer>) -> CosmeticSpec {
    CosmeticSpec {
        layers,
        card_radius: None,
        show_on_profile_page: None,
    }
}

fn decoration_spec(key: &str, stops: &[&str]) -> CosmeticSpec {
    if key == "intersex" {
        return spec_of(vec![
            smooth_ring(vec!["#FFD800".to_owned()], 0.08, None),
            smooth_ring(vec!["#7902AA".to_owned()], 0.025, Some(-0.03)),
        ]);
    }
    spec_of(vec![smooth_ring(owned_stops(stops), 0.06, None)])
}

fn flag_fill(stops: &[&str]) -> CosmeticSpec {
    spec_of(vec![CosmeticLayer::Fill(CosmeticFillLayer {
        stops: owned_stops(stops),
        angle: Some(90.0),
        animation: None,
    })])
}

fn flag_frame(stops: &[&str]) -> CosmeticSpec {
    spec_of(vec![smooth_ring(owned_stops(stops), 0.03, Some(0.02))])
}

pub fn cosmetic_templates(kind: CosmeticKind) -> Vec<CosmeticTemplate> {
    PRIDE_FLAGS
        .iter()
        .filter_map(|(key, stops)| {
            let spec = match kind {
                CosmeticKind::Decoration => decoration_spec(key, stops),
                CosmeticKind::Nameplate | CosmeticKind::ProfileEffect => flag_fill(stops),
                CosmeticKind::ProfileFrame => flag_frame(stops),
                CosmeticKind::Unknown => return None,
            };
            Some(CosmeticTemplate { key, kind, spec })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rename(state: &mut CosmeticCreatorState, name: &str) {
        state.last_change_at = None;
        state.set_values(DraftChanges {
            name: Some(name.to_owned()),
            ..DraftChanges::default()
        });
    }

    #[test]
    fn default_specs_match_each_kind() {
        assert!(
            create_default_spec(CosmeticKind::ProfileEffect)
                .layers
                .is_empty()
        );
        assert!(matches!(
            create_default_spec(CosmeticKind::Nameplate).layers[0],
            CosmeticLayer::Fill(_)
        ));
        assert!(matches!(
            create_default_spec(CosmeticKind::ProfileFrame).layers[0],
            CosmeticLayer::Ring(_)
        ));
    }

    #[test]
    fn undo_and_redo_walk_history() {
        let mut state = CosmeticCreatorState::default();
        rename(&mut state, "First");
        rename(&mut state, "Second");
        assert!(state.is_dirty());
        state.undo();
        assert_eq!(state.values.name, "First");
        state.undo();
        assert_eq!(state.values.name, "");
        assert!(!state.is_dirty());
        assert!(!state.can_undo());
        state.redo();
        state.redo();
        assert_eq!(state.values.name, "Second");
        assert!(!state.can_redo());
    }

    #[test]
    fn quick_edits_coalesce_into_one_step() {
        let mut state = CosmeticCreatorState::default();
        state.set_values(DraftChanges {
            name: Some("A".to_owned()),
            ..DraftChanges::default()
        });
        state.set_values(DraftChanges {
            name: Some("AB".to_owned()),
            ..DraftChanges::default()
        });
        state.undo();
        assert_eq!(state.values.name, "");
    }

    #[test]
    fn history_keeps_the_last_hundred_steps() {
        let mut state = CosmeticCreatorState::default();
        for step in 0..120 {
            rename(&mut state, &step.to_string());
        }
        assert_eq!(state.past.len(), HISTORY_LIMIT);
    }

    #[test]
    fn layer_edits_keep_the_selection() {
        let mut state = CosmeticCreatorState::default();
        state.add_layer(CosmeticLayerType::Glow);
        state.add_layer(CosmeticLayerType::Orbit);
        assert_eq!(state.selected_layer_index, Some(2));
        state.move_layer(2, -1);
        assert_eq!(state.selected_layer_index, Some(1));
        assert!(matches!(
            state.values.spec.layers[1],
            CosmeticLayer::Orbit(_)
        ));
        state.reorder_layer(0, 2);
        assert_eq!(state.selected_layer_index, Some(0));
        assert!(matches!(
            state.selected_layer(),
            Some(CosmeticLayer::Orbit(_))
        ));
        state.remove_layer(2);
        assert_eq!(state.values.spec.layers.len(), 2);
        state.remove_layer(1);
        state.remove_layer(0);
        assert_eq!(state.selected_layer_index, None);
    }

    #[test]
    fn templates_start_dirty_against_a_blank_draft() {
        let mut state = CosmeticCreatorState::default();
        let template = cosmetic_templates(CosmeticKind::Nameplate)
            .into_iter()
            .next()
            .unwrap();
        state.start_new(
            CosmeticKind::Nameplate,
            Some(("Rainbow".to_owned(), template.spec)),
        );
        assert!(state.is_dirty());
        assert_eq!(state.current_page, CosmeticCreatorPage::Details);
        state.reset_to_baseline();
        assert!(!state.is_dirty());
    }

    #[test]
    fn templates_cover_every_flag_per_kind() {
        let decorations = cosmetic_templates(CosmeticKind::Decoration);
        assert_eq!(decorations.len(), 14);
        let intersex = decorations
            .iter()
            .find(|template| template.key == "intersex")
            .unwrap();
        assert_eq!(intersex.spec.layers.len(), 2);
        let frame = &cosmetic_templates(CosmeticKind::ProfileFrame)[0];
        assert!(
            matches!(&frame.spec.layers[0], CosmeticLayer::Ring(ring) if ring.offset == Some(0.02))
        );
    }

    #[test]
    fn equipped_state_follows_member_overrides() {
        let user: EquippedCosmetics = serde_json::from_str(r#"{"nameplate":"1"}"#).unwrap();
        let none_here: EquippedCosmetics = serde_json::from_str(r#"{"nameplate":null}"#).unwrap();
        let main = equipped_state(CosmeticKind::Nameplate, Some(&user), None);
        assert!(main.using_main);
        assert_eq!(main.effective_id.as_deref(), Some("1"));
        let hidden = equipped_state(CosmeticKind::Nameplate, Some(&user), Some(&none_here));
        assert!(hidden.none_here && !hidden.using_main);
    }
}
