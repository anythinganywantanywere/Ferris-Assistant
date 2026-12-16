//! Fluent-based locale loader. Locale files under `locales/<lang>/*.ftl` are
//! grouped per module and embedded at compile time (no runtime file IO).

use std::collections::HashMap;
use std::sync::LazyLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

macro_rules! locale_files {
    ($lang:literal) => {
        &[
            (
                "core",
                include_str!(concat!("../../../locales/", $lang, "/core.ftl")),
            ),
            (
                "moderation",
                include_str!(concat!("../../../locales/", $lang, "/moderation.ftl")),
            ),
            (
                "content",
                include_str!(concat!("../../../locales/", $lang, "/content.ftl")),
            ),
            (
                "protection",
                include_str!(concat!("../../../locales/", $lang, "/protection.ftl")),
            ),
            (
                "federation",
                include_str!(concat!("../../../locales/", $lang, "/federation.ftl")),
            ),
            (
                "admin",
                include_str!(concat!("../../../locales/", $lang, "/admin.ftl")),
            ),
            (
                "help",
                include_str!(concat!("../../../locales/", $lang, "/help.ftl")),
            ),
            (
                "misc",
                include_str!(concat!("../../../locales/", $lang, "/misc.ftl")),
            ),
        ]
    };
}

fn build_bundle(files: &[(&str, &str)], lang: &str) -> Option<FluentBundle<FluentResource>> {
    let langid: LanguageIdentifier = lang.parse().ok()?;
    let mut bundle = FluentBundle::new_concurrent(vec![langid]);
    bundle.set_use_isolating(false);
    for (_, src) in files {
        let res = match FluentResource::try_new((*src).to_string()) {
            Ok(r) => r,
            Err((_, errs)) => {
                tracing::error!(lang, ?errs, "locale parse errors");
                return None;
            }
        };
        if let Err(errs) = bundle.add_resource(res) {
            tracing::error!(lang, ?errs, "locale bundle errors");
            return None;
        }
    }
    Some(bundle)
}

static BUNDLES: LazyLock<HashMap<&'static str, FluentBundle<FluentResource>>> =
    LazyLock::new(|| {
        let mut map = HashMap::new();
        if let Some(b) = build_bundle(locale_files!("en"), "en") {
            map.insert("en", b);
        }
        if let Some(b) = build_bundle(locale_files!("id"), "id") {
            map.insert("id", b);
        }
        map
    });

fn format_key(lang: &str, key: &str, args: Option<&FluentArgs>) -> String {
    let bundle = BUNDLES.get(lang).or_else(|| BUNDLES.get("en"));
    let Some(bundle) = bundle else {
        return key.to_string();
    };
    let msg = match bundle.get_message(key) {
        Some(m) => m,
        None => {
            if lang != "en"
                && let Some(en) = BUNDLES.get("en")
                && let Some(m) = en.get_message(key)
                && let Some(p) = m.value()
            {
                let mut errors = Vec::new();
                return en.format_pattern(p, args, &mut errors).to_string();
            }
            return key.to_string();
        }
    };
    let Some(pattern) = msg.value() else {
        return key.to_string();
    };
    let mut errors = Vec::new();
    bundle
        .format_pattern(pattern, args, &mut errors)
        .to_string()
}

/// Translate `key` in `lang`, falling back to English and then to the key.
pub fn t(lang: &str, key: &str) -> String {
    format_key(lang, key, None)
}

/// Translate and substitute positional placeholders: `{0}` = `{$a0}`, etc.
pub fn tf(lang: &str, key: &str, args: &[&str]) -> String {
    let mut fa = FluentArgs::new();
    for (i, a) in args.iter().enumerate() {
        fa.set(format!("a{i}"), FluentValue::from(*a));
    }
    format_key(lang, key, Some(&fa))
}

/// Translate with named placeholders: `{name}` = `{$name}` in the FTL file.
pub fn tfn(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let mut fa = FluentArgs::new();
    for (k, v) in args {
        fa.set(*k, FluentValue::from(*v));
    }
    format_key(lang, key, Some(&fa))
}

/// Available languages shipped with the bot.
pub fn available() -> &'static [&'static str] {
    &["en", "id"]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_locales_and_formats() {
        assert!(t("en", "start").contains("Ferris"));
        assert!(t("id", "start").to_lowercase().contains("bot"));
        let s = tf("en", "help_module_page", &["1", "2", "10"]);
        assert!(s.contains("1/2") && s.contains("10"), "got: {s:?}");
        assert_eq!(t("en", "definitely_missing_key"), "definitely_missing_key");
    }
}
