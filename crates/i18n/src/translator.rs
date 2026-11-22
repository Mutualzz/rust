use std::collections::HashMap;
use std::fmt::Display;

use serde_json::Value;

use crate::catalog::{NAMESPACES, namespace_source};
use crate::plural::plural_category;
use crate::resources::{DEFAULT_LOCALE, resolve_locale};

pub const DEFAULT_NAMESPACE: &str = "common";
const NAMESPACE_SEPARATOR: char = ':';
const KEY_SEPARATOR: char = '.';

pub type TranslationArgs<'a> = &'a [(&'a str, &'a dyn Display)];

pub struct Translator {
    locale: &'static str,
    bundles: HashMap<(&'static str, &'static str), Value>,
}

fn load_bundles(locale: &'static str, bundles: &mut HashMap<(&'static str, &'static str), Value>) {
    for namespace in NAMESPACES {
        if bundles.contains_key(&(locale, namespace)) {
            continue;
        }
        let parsed = namespace_source(locale, namespace)
            .and_then(|source| serde_json::from_str(source).ok())
            .unwrap_or(Value::Null);
        bundles.insert((locale, namespace), parsed);
    }
}

fn split_namespace(key: &str) -> (&'static str, &str) {
    if let Some((prefix, rest)) = key.split_once(NAMESPACE_SEPARATOR)
        && let Some(namespace) = NAMESPACES.iter().find(|namespace| **namespace == prefix)
    {
        return (namespace, rest);
    }
    (DEFAULT_NAMESPACE, key)
}

fn lookup<'a>(root: &'a Value, key: &str) -> Option<&'a str> {
    key.split(KEY_SEPARATOR)
        .try_fold(root, |node, part| node.get(part))
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

pub fn interpolate(template: &str, args: TranslationArgs, count: Option<i64>) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find("}}") else {
            output.push_str(&rest[start..]);
            return output;
        };
        let name = after_open[..end].trim();
        let value = args
            .iter()
            .find(|(arg_name, _value)| *arg_name == name)
            .map(|(_name, value)| value.to_string())
            .or_else(|| {
                (name == "count")
                    .then_some(count)
                    .flatten()
                    .map(|count| count.to_string())
            });
        match value {
            Some(value) => output.push_str(&value),
            None => output.push_str(&rest[start..start + 2 + end + 2]),
        }
        rest = &after_open[end + 2..];
    }
    output.push_str(rest);
    output
}

impl Translator {
    pub fn new(locale: &str) -> Self {
        let mut translator = Self {
            locale: DEFAULT_LOCALE,
            bundles: HashMap::new(),
        };
        load_bundles(DEFAULT_LOCALE, &mut translator.bundles);
        translator.set_locale(locale);
        translator
    }

    pub fn locale(&self) -> &'static str {
        self.locale
    }

    pub fn set_locale(&mut self, locale: &str) {
        let resolved = resolve_locale(Some(locale));
        self.bundles.retain(|(bundle_locale, _namespace), _value| {
            *bundle_locale == DEFAULT_LOCALE || *bundle_locale == resolved
        });
        load_bundles(resolved, &mut self.bundles);
        self.locale = resolved;
    }

    fn resolve(&self, key: &str, count: Option<i64>) -> Option<&str> {
        let (namespace, path) = split_namespace(key);
        let mut locales = vec![self.locale];
        if self.locale != DEFAULT_LOCALE {
            locales.push(DEFAULT_LOCALE);
        }
        locales.into_iter().find_map(|locale| {
            let root = self.bundles.get(&(locale, namespace))?;
            let plural = count.and_then(|count| {
                let suffix = plural_category(locale, count).suffix();
                lookup(root, &format!("{path}{suffix}"))
            });
            plural.or_else(|| lookup(root, path))
        })
    }

    pub fn translate(&self, key: &str, count: Option<i64>, args: TranslationArgs) -> String {
        match self.resolve(key, count) {
            Some(template) => interpolate(template, args, count),
            None => split_namespace(key).1.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_nested_keys_with_namespaces() {
        let translator = Translator::new("en");
        assert_eq!(translator.translate("common:close", None, &[]), "Close");
        assert_eq!(translator.translate("close", None, &[]), "Close");
        assert_eq!(
            translator.translate("settings:profile.preview", None, &[]),
            "Preview"
        );
        assert_eq!(
            translator.translate("settings:does.not.exist", None, &[]),
            "does.not.exist"
        );
    }

    #[test]
    fn interpolates_and_keeps_unknown_placeholders() {
        let name = "Azrael";
        assert_eq!(
            interpolate("Hi {{ name }} and {{other}}", &[("name", &name)], None),
            "Hi Azrael and {{other}}"
        );
        assert_eq!(interpolate("{{count}} left", &[], Some(3)), "3 left");
        assert_eq!(interpolate("open {{ end", &[], None), "open {{ end");
    }

    #[test]
    fn picks_plural_forms_per_locale_and_falls_back_to_english() {
        let mut translator = Translator::new("en");
        let english_one =
            translator.translate("settings:minecraftBridge.activitySummary", Some(1), &[]);
        let english_other =
            translator.translate("settings:minecraftBridge.activitySummary", Some(5), &[]);
        assert_ne!(english_one, english_other);
        assert!(english_other.contains('5'));
        translator.set_locale("ru");
        assert_eq!(translator.locale(), "ru");
        let russian_many =
            translator.translate("settings:minecraftBridge.activitySummary", Some(5), &[]);
        assert_ne!(russian_many, english_other);
        assert!(russian_many.contains('5'));
    }

    #[test]
    fn every_locale_parses() {
        for locale in crate::catalog::SUPPORTED_LOCALES {
            for namespace in NAMESPACES {
                let source = namespace_source(locale, namespace).expect("bundled");
                assert!(
                    serde_json::from_str::<Value>(source).is_ok(),
                    "{locale}/{namespace} is not valid JSON"
                );
            }
        }
    }
}
