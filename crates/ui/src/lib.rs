mod accessibility;
mod assets;
mod avatar;
mod button;
mod button_group;
mod calendar;
mod chart;
mod checkbox;
mod checkbox_group;
mod circular_progress;
mod color_picker;
mod divider;
mod drawer;
mod editable_context_menu;
mod focus_on_mouse_down;
mod focus_target;
mod icon_button;
mod icon_slot;
mod input;
mod input_base;
mod input_color;
mod input_datetime;
mod input_number;
mod input_password;
mod input_root;
mod linear_progress;
mod link;
mod list;
mod modal;
mod occluder;
mod paper;
mod pointer_events;
mod popover;
mod radio;
mod select;
mod skeleton;
mod slider;
mod spellcheck;
mod surface;
mod switch;
mod text_selection;
mod textarea;
mod theme_provider;
mod time_picker;
mod tooltip;
mod typography;
mod ui_labels;
mod use_theme;

use gpui::App;

pub use accessibility::{
    high_contrast, high_contrast_outline, reduced_motion, set_high_contrast, set_reduced_motion,
    set_system_reduced_motion,
};
pub const CONTROL_TRANSITION: std::time::Duration = std::time::Duration::from_millis(300);
pub const QUICK_TRANSITION: std::time::Duration = std::time::Duration::from_millis(200);

pub fn css_ease_in_out(progress: f32) -> f32 {
    gpui::cubic_bezier(0.42, 0.0, 0.58, 1.0)(progress)
}

pub fn css_ease_out(progress: f32) -> f32 {
    gpui::cubic_bezier(0.0, 0.0, 0.58, 1.0)(progress)
}

pub use assets::UiAssets;
pub use avatar::{Avatar, AvatarProps, AvatarStyles, avatar_initials, resolve_avatar_styles};
pub use button::{
    Button, ButtonColor, ButtonContainerStyles, ButtonJoin, ButtonProps, HorizontalAlign,
    resolve_button_container_styles,
};
pub use button_group::{ButtonGroup, ButtonGroupItem, ButtonGroupProps};
pub use calendar::{
    Calendar, CalendarChangeHandler, CalendarLocale, CalendarView, DateTimeType, HourCycle,
    PatternPart, calendar_locale, clamp_date_time, format_date_time_value, format_full_date,
    format_month_year, format_year, locale_hour_cycle, parse_date_time_value,
};
pub use chart::{
    Chart, ChartFormatter, ChartLabelFormatter, ChartProps, ChartSeries, ChartType,
    default_format_value, label_tick_indexes, nice_ticks,
};
pub use checkbox::{Checkbox, CheckboxProps, CheckboxStyles, resolve_checkbox_styles};
pub use checkbox_group::{CheckboxGroup, CheckboxGroupProps, toggle_group_value};
pub use circular_progress::{CircularProgress, CircularProgressProps};
pub use color_picker::{
    COLOR_PICKER_WIDTH, ColorPicker, add_recent_colors, first_color_hex, gradient_stop_hexes,
    is_gradient_value, on_recent_colors_change, random_linear_gradient, recent_colors,
    set_recent_colors,
};
pub use divider::{
    DividerColor, DividerInset, DividerOrientation, DividerProps, DividerText, DividerVariant,
    divider, divider_with_text,
};
pub use drawer::{
    Drawer, DrawerAnchor, DrawerCloseHandler, DrawerProps, drawer_extent, hidden_drawer_offset,
};
pub use editable_context_menu::{EditableContextMenuRequest, set_editable_context_menu_handler};
pub use focus_on_mouse_down::FocusOnMouseDown;
pub use focus_target::KeyTarget;
pub use icon_button::{
    IconButton, IconButtonContainerStyles, IconButtonProps, resolve_icon_button_container_styles,
};
pub use icon_slot::icon_slot;
pub use input::{Input, InputProps};
pub use input_base::{
    EnterNewlineRule, InlineBox, InputAtoms, InputBaseSize, InputDecoration, InputLineStyle,
    InputState, InputStateEvent, InputTextMetrics, InputTextStyle, InputType, PastedFile,
    PastedFilesEvent, TextLayer, resolve_input_base_size,
};
pub use input_color::{InputColor, InputColorProps, is_valid_hex};
pub use input_datetime::{
    DateTimeChangeHandler, DateTimeInputEvent, DateTimeInputState, format_display_value,
    parse_display_value,
};
pub use input_number::{InputNumber, InputNumberProps, parse_float};
pub use input_password::{password_icon_size, resolve_password_icon_color};
pub use input_root::{InputInteractionStyles, InputRootStyles, resolve_input_root_styles};
pub use linear_progress::{
    BarFrame, LinearProgress, LinearProgressAnimation, LinearProgressLength, LinearProgressProps,
    indeterminate_frame,
};
pub use link::{Link, LinkProps, LinkUnderline};
pub use list::{
    List, ListItem, ListItemButton, ListMarker, ListProps, ListSurface, resolve_list_surface,
};
pub use modal::{Modal, ModalCloseHandler, ModalLayout};
pub use occluder::{begin_occluder_frame, occluder, occluder_bounds};
pub use paper::{PaperProps, PaperStyles, PaperVariant, paper, resolve_paper_styles};
pub use pointer_events::{PointerEventsNone, pointer_events_none};
pub use popover::{
    Popover, PopoverAlign, PopoverOpenChangeHandler, PopoverPlacement, PopoverProps,
    best_popover_placement,
};
pub use radio::{Radio, RadioProps, radio_group};
pub use select::{
    OptionContent, OptionStyles, Select, SelectOption, SelectProps, SelectSize, SelectStyles,
    resolve_option_styles, resolve_select_size, resolve_select_styles,
};
pub use skeleton::{
    Skeleton, SkeletonAnimation, SkeletonLength, SkeletonProps, SkeletonVariant, cubic_bezier,
};
pub use slider::{
    Slider, SliderDimensions, SliderOrientation, SliderProps, SliderValueLabelDisplay,
    resolve_slider_dimensions,
};
pub use spellcheck::{invalidate_spellcheck, set_spellcheck_enabled, set_spellcheck_provider};
pub use surface::{Surface, SurfaceLayers, surface};
pub use switch::{
    Switch, SwitchDimensions, SwitchProps, SwitchTrackStyles, resolve_switch_dimensions,
    resolve_switch_track_styles,
};
pub use text_selection::{CopySelectedText, copy_selected_text};
pub use textarea::{Textarea, TextareaProps};
pub use theme_provider::{
    ScopedTheme, change_theme, has_wallpaper, scoped_theme, set_wallpaper_active,
    with_scoped_theme, with_scoped_theme_and_wallpaper,
};
pub use time_picker::TimePicker;
pub use tooltip::{Tooltip, TooltipFragment, TooltipPlacement, TooltipProps};
pub use typography::{
    StyledNumerals, StyledTypography, TypographyVariant, TypographyVariantStyles,
    resolve_typography_variant,
};
pub use ui_labels::{UiLabels, set_ui_labels, ui_labels, ui_locale};
pub use use_theme::ActiveTheme;

pub fn init(cx: &mut App) {
    theme_provider::init(cx);
    focus_target::init(cx);
    input_base::bind_keys(cx);
    text_selection::bind_keys(cx);
}
