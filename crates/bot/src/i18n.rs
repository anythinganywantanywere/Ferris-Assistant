//! Locale loader. Sources are `locales/en.yml` and `locales/id.yml`
//! (flat key -> text), loaded at compile time.

use std::collections::HashMap;
use std::sync::LazyLock;

static TRANSLATIONS: LazyLock<HashMap<&'static str, HashMap<String, String>>> =
    LazyLock::new(|| {
        let mut map = HashMap::new();
        for (lang, src) in [
            ("en", include_str!("../../../locales/en.yml")),
            ("id", include_str!("../../../locales/id.yml")),
        ] {
            let parsed: HashMap<String, String> = serde_yaml::from_str(src).unwrap_or_default();
            map.insert(lang, parsed);
        }
        map
    });

/// Translate `key` in `lang`, falling back to English and then to the key.
pub fn t(lang: &str, key: &str) -> String {
    if let Some(map) = TRANSLATIONS.get(lang)
        && let Some(v) = map.get(key)
    {
        return v.clone();
    }
    if let Some(v) = TRANSLATIONS.get("en").and_then(|m| m.get(key)) {
        return v.clone();
    }
    key.to_string()
}

/// Translate and substitute `{0}`, `{1}`, ... placeholders.
pub fn tf(lang: &str, key: &str, args: &[&str]) -> String {
    let mut out = t(lang, key);
    for (i, arg) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), arg);
    }
    out
}

/// Translate with named placeholders: `{name}` is replaced from `args`.
pub fn tfn(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = t(lang, key);
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Available languages shipped with the bot.
pub fn available() -> &'static [&'static str] {
    &["en", "id"]
}
