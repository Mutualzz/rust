use std::rc::Rc;

use gpui::SharedString;
use mutualzz_ui_core::ColorValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartType {
    #[default]
    Line,
    Bar,
}

#[derive(Clone)]
pub struct ChartSeries {
    pub id: SharedString,
    pub label: SharedString,
    pub values: Vec<f64>,
    pub color: Option<ColorValue>,
}

pub type ChartFormatter = Rc<dyn Fn(f64) -> SharedString>;
pub type ChartLabelFormatter = Rc<dyn Fn(&str) -> SharedString>;

#[derive(Clone)]
pub struct ChartProps {
    pub labels: Vec<SharedString>,
    pub series: Vec<ChartSeries>,
    pub chart_type: ChartType,
    pub height: f32,
    pub aria_label: SharedString,
    pub format_value: Option<ChartFormatter>,
    pub format_label: Option<ChartLabelFormatter>,
    pub format_tick: Option<ChartLabelFormatter>,
}

impl Default for ChartProps {
    fn default() -> Self {
        Self {
            labels: Vec::new(),
            series: Vec::new(),
            chart_type: ChartType::Line,
            height: 200.0,
            aria_label: SharedString::default(),
            format_value: None,
            format_label: None,
            format_tick: None,
        }
    }
}
