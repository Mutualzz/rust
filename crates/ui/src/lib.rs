mod accessibility;
mod assets;
mod button;
mod button_group;
mod checkbox;
mod circular_progress;
mod color_picker;
mod divider;
mod editable_context_menu;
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
mod modal;
mod occluder;
mod paper;
mod radio;
mod select;
mod skeleton;
mod slider;
mod spellcheck;
mod surface;
mod switch;
mod textarea;
mod theme_provider;
mod tooltip;
mod typography;
mod use_theme;

use gpui::App;

pub use accessibility::{
    high_contrast, high_contrast_outline, reduced_motion, set_high_contrast, set_reduced_motion,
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
pub use button::{
    Button, ButtonColor, ButtonContainerStyles, ButtonJoin, ButtonProps, HorizontalAlign,
    resolve_button_container_styles,
};
pub use button_group::{ButtonGroup, ButtonGroupItem, ButtonGroupProps};
pub use checkbox::{Checkbox, CheckboxProps, CheckboxStyles, resolve_checkbox_styles};
pub use circular_progress::{CircularProgress, CircularProgressProps};
pub use color_picker::{
    ColorPicker, GradientColorPicker, first_color_hex, is_gradient_value, random_linear_gradient,
};
pub use divider::{
    DividerColor, DividerInset, DividerOrientation, DividerProps, DividerText, divider,
    divider_with_text,
};
pub use editable_context_menu::{EditableContextMenuRequest, set_editable_context_menu_handler};
pub use icon_button::{
    IconButton, IconButtonContainerStyles, IconButtonProps, resolve_icon_button_container_styles,
};
pub use icon_slot::icon_slot;
pub use input::{Input, InputProps};
pub use input_base::{
    EnterNewlineRule, InputAtoms, InputBaseSize, InputState, InputStateEvent, InputType,
    PastedFile, PastedFilesEvent, resolve_input_base_size,
};
pub use input_color::{InputColor, InputColorProps, is_valid_hex};
pub use input_datetime::{
    DateTimeChangeHandler, DateTimeFields, DateTimeInputEvent, DateTimeInputState, DateTimeSegment,
    Meridiem,
};
pub use input_number::{InputNumber, InputNumberProps, parse_float};
pub use input_password::{password_icon_size, resolve_password_icon_color};
pub use input_root::{InputInteractionStyles, InputRootStyles, resolve_input_root_styles};
pub use linear_progress::{LinearProgress, LinearProgressLength, LinearProgressProps};
pub use modal::{Modal, ModalCloseHandler};
pub use occluder::{begin_occluder_frame, occluder, occluder_bounds};
pub use paper::{PaperProps, PaperStyles, PaperVariant, paper, resolve_paper_styles};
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
pub use textarea::{Textarea, TextareaProps};
pub use theme_provider::{change_theme, has_wallpaper, set_wallpaper_active, with_scoped_theme};
pub use tooltip::{Tooltip, TooltipPlacement, TooltipProps};
pub use typography::{StyledNumerals, StyledTypography};
pub use use_theme::ActiveTheme;

pub fn init(cx: &mut App) {
    theme_provider::init(cx);
    input_base::bind_keys(cx);
}
