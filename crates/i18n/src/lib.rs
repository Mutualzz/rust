mod calendar;
mod catalog;
mod list_format;
mod locale_data;
mod locale_data_types;
mod plural;
mod relative_time;
mod resources;
mod rich;
mod timestamp_format;
mod timestamp_locale_data;
mod translator;

use std::sync::{LazyLock, RwLock};

pub use calendar::{CalendarBucket, CalendarTime, NEXT_WEEK_FORMAT, calendar_format, format_dayjs};
pub use catalog::{LOCALE_NATIVE_NAMES, NAMESPACES, SUPPORTED_LOCALES};
pub use list_format::conjunction_list_for;
pub use plural::{PluralCategory, plural_category};
pub use relative_time::{RelativeUnit, relative_time_text};
pub use resources::{DEFAULT_LOCALE, is_supported_locale, resolve_locale};
pub use rich::{RichSegment, rich_segments};
pub use timestamp_format::{
    AbsoluteTimestampStyle, absolute_timestamp_text, relative_timestamp_text, weekday_name,
};
pub use translator::{DEFAULT_NAMESPACE, TranslationArgs, Translator, interpolate};

static TRANSLATOR: LazyLock<RwLock<Translator>> =
    LazyLock::new(|| RwLock::new(Translator::new(DEFAULT_LOCALE)));

pub fn set_locale(locale: &str) {
    if let Ok(mut translator) = TRANSLATOR.write() {
        translator.set_locale(locale);
    }
}

pub fn current_locale() -> &'static str {
    TRANSLATOR
        .read()
        .map(|translator| translator.locale())
        .unwrap_or(DEFAULT_LOCALE)
}

pub fn locale_native_name(locale: &str) -> &'static str {
    LOCALE_NATIVE_NAMES
        .iter()
        .find(|(code, _name)| *code == locale)
        .map(|(_code, name)| *name)
        .unwrap_or_default()
}

fn translate(key: &str, count: Option<i64>, args: TranslationArgs) -> String {
    match TRANSLATOR.read() {
        Ok(translator) => translator.translate(key, count, args),
        Err(_poisoned) => key.to_owned(),
    }
}

pub fn t(key: &str) -> String {
    translate(key, None, &[])
}

pub fn t_args(key: &str, args: TranslationArgs) -> String {
    translate(key, None, args)
}

pub fn t_count(key: &str, count: i64, args: TranslationArgs) -> String {
    translate(key, Some(count), args)
}

pub fn calendar(day_offset: i64, time: &CalendarTime) -> String {
    calendar_format(current_locale(), day_offset, time, t)
}

pub fn format_date(format: &str, time: &CalendarTime) -> String {
    format_dayjs(current_locale(), format, time)
}

pub fn conjunction_list(items: &[String]) -> String {
    conjunction_list_for(current_locale(), items)
}

pub fn relative_time(unit: RelativeUnit, number: i64, future: bool) -> String {
    relative_time_text(current_locale(), unit, number, future)
}
