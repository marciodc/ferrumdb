use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Supported UI locales for externalized FerrumDB strings.
///
/// `System` (the default) automatically resolves to the operating system's
/// active language at runtime, falling back to `EnUs` when unrecognized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiLocale {
    #[default]
    System,
    PtBr,
    EnUs,
    EsEs,
    FrFr,
    DeDe,
    ZhCn,
    JaJp,
}

impl UiLocale {
    /// All selectable options in the preferences UI, starting with `System`.
    pub const ALL: &'static [Self] = &[
        Self::System,
        Self::PtBr,
        Self::EnUs,
        Self::EsEs,
        Self::FrFr,
        Self::DeDe,
        Self::ZhCn,
        Self::JaJp,
    ];

    /// Concrete target languages that have embedded translation catalogs.
    pub const LANGUAGES: &'static [Self] = &[
        Self::PtBr,
        Self::EnUs,
        Self::EsEs,
        Self::FrFr,
        Self::DeDe,
        Self::ZhCn,
        Self::JaJp,
    ];

    /// BCP-47 language code (or `"system"` for automatic OS detection).
    pub fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::PtBr => "pt-BR",
            Self::EnUs => "en-US",
            Self::EsEs => "es-ES",
            Self::FrFr => "fr-FR",
            Self::DeDe => "de-DE",
            Self::ZhCn => "zh-CN",
            Self::JaJp => "ja-JP",
        }
    }

    /// Native display name for concrete languages, or localized auto label.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::PtBr => "Português (BR)",
            Self::EnUs => "English (US)",
            Self::EsEs => "Español",
            Self::FrFr => "Français",
            Self::DeDe => "Deutsch",
            Self::ZhCn => "简体中文",
            Self::JaJp => "日本語",
        }
    }

    /// Human-readable label for UI selectors (includes resolved OS language for `System`).
    pub fn label(self) -> String {
        match self {
            Self::System => {
                let detected = Self::detect_system();
                tf(detected, "prefs.language_auto", &[("lang", detected.native_name())])
            }
            other => other.native_name().to_string(),
        }
    }

    /// Parse a persisted locale code or environment locale tag.
    pub fn from_code(code: &str) -> Self {
        let trimmed = code.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("system")
            || trimmed.eq_ignore_ascii_case("auto")
        {
            return Self::System;
        }
        detect_locale_from_env_str(trimmed).unwrap_or(Self::System)
    }

    /// Detect the operating system UI language from standard locale environment variables.
    pub fn detect_system() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var)
                && let Some(locale) = detect_locale_from_env_str(&val)
            {
                return locale;
            }
        }
        Self::EnUs
    }

    /// Resolve `System` into a concrete catalog language.
    pub fn resolve(self) -> Self {
        match self {
            Self::System => Self::detect_system(),
            other => other,
        }
    }
}

/// Maps a POSIX/BCP-47 locale string (e.g. `"pt_BR.UTF-8"`, `"es-ES"`) to a concrete `UiLocale`.
fn detect_locale_from_env_str(raw: &str) -> Option<UiLocale> {
    let base = raw
        .trim()
        .split(['.', '@'])
        .next()
        .unwrap_or("")
        .trim()
        .replace('_', "-")
        .to_ascii_lowercase();

    if base.is_empty() || base == "c" || base == "posix" {
        return None;
    }

    if base.starts_with("pt") {
        Some(UiLocale::PtBr)
    } else if base.starts_with("es") {
        Some(UiLocale::EsEs)
    } else if base.starts_with("fr") {
        Some(UiLocale::FrFr)
    } else if base.starts_with("de") {
        Some(UiLocale::DeDe)
    } else if base.starts_with("zh") {
        Some(UiLocale::ZhCn)
    } else if base.starts_with("ja") {
        Some(UiLocale::JaJp)
    } else if base.starts_with("en") {
        Some(UiLocale::EnUs)
    } else {
        None
    }
}

fn parse_catalog(json: &str) -> HashMap<String, String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn catalog_for(locale: UiLocale) -> &'static HashMap<String, String> {
    static PT_BR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static EN_US: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ES_ES: OnceLock<HashMap<String, String>> = OnceLock::new();
    static FR_FR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static DE_DE: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ZH_CN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static JA_JP: OnceLock<HashMap<String, String>> = OnceLock::new();

    match locale.resolve() {
        UiLocale::PtBr => PT_BR.get_or_init(|| parse_catalog(include_str!("../locales/pt-BR.json"))),
        UiLocale::EnUs => EN_US.get_or_init(|| parse_catalog(include_str!("../locales/en-US.json"))),
        UiLocale::EsEs => ES_ES.get_or_init(|| parse_catalog(include_str!("../locales/es-ES.json"))),
        UiLocale::FrFr => FR_FR.get_or_init(|| parse_catalog(include_str!("../locales/fr-FR.json"))),
        UiLocale::DeDe => DE_DE.get_or_init(|| parse_catalog(include_str!("../locales/de-DE.json"))),
        UiLocale::ZhCn => ZH_CN.get_or_init(|| parse_catalog(include_str!("../locales/zh-CN.json"))),
        UiLocale::JaJp => JA_JP.get_or_init(|| parse_catalog(include_str!("../locales/ja-JP.json"))),
        UiLocale::System => unreachable!("resolve() never returns System"),
    }
}

/// Externalized UI translation lookup with fallback (`target -> en-US -> pt-BR -> ""`).
pub fn translate(locale: UiLocale, key: &str) -> &'static str {
    let resolved = locale.resolve();
    if let Some(val) = catalog_for(resolved).get(key) {
        return val.as_str();
    }
    if resolved != UiLocale::EnUs
        && let Some(val) = catalog_for(UiLocale::EnUs).get(key)
    {
        return val.as_str();
    }
    if resolved != UiLocale::PtBr
        && let Some(val) = catalog_for(UiLocale::PtBr).get(key)
    {
        return val.as_str();
    }
    ""
}

/// Convenience translation lookup that falls back to `key` if no translation is found.
pub fn t(locale: UiLocale, key: &str) -> &str {
    let resolved = translate(locale, key);
    if resolved.is_empty() { key } else { resolved }
}

/// Parameterized translation lookup replacing `{name}` placeholders.
pub fn tf(locale: UiLocale, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = t(locale, key).to_string();
    for (name, value) in args {
        let needle = format!("{{{name}}}");
        out = out.replace(&needle, value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn default_locale_is_system() {
        assert_eq!(UiLocale::default(), UiLocale::System);
        assert_eq!(UiLocale::from_code("system"), UiLocale::System);
        assert_eq!(UiLocale::from_code("auto"), UiLocale::System);
        assert_eq!(UiLocale::from_code(""), UiLocale::System);
    }

    #[test]
    fn resolves_translations_for_supported_locales() {
        assert_eq!(translate(UiLocale::PtBr, "prefs.title"), "Preferências");
        assert_eq!(translate(UiLocale::EnUs, "prefs.title"), "Preferences");
        assert_eq!(translate(UiLocale::EsEs, "prefs.title"), "Preferencias");
        assert_eq!(translate(UiLocale::FrFr, "prefs.title"), "Préférences");
        assert_eq!(translate(UiLocale::DeDe, "prefs.title"), "Einstellungen");
        assert_eq!(translate(UiLocale::ZhCn, "prefs.title"), "首选项");
        assert_eq!(translate(UiLocale::JaJp, "prefs.title"), "環境設定");
        assert_eq!(UiLocale::from_code("en-US"), UiLocale::EnUs);
        assert_eq!(UiLocale::from_code("ja_JP.UTF-8"), UiLocale::JaJp);
    }

    #[test]
    fn detects_os_locale_strings_and_falls_back() {
        assert_eq!(detect_locale_from_env_str("pt_BR.UTF-8"), Some(UiLocale::PtBr));
        assert_eq!(detect_locale_from_env_str("en_US.UTF-8"), Some(UiLocale::EnUs));
        assert_eq!(detect_locale_from_env_str("es_MX.UTF-8"), Some(UiLocale::EsEs));
        assert_eq!(detect_locale_from_env_str("fr_CA@euro"), Some(UiLocale::FrFr));
        assert_eq!(detect_locale_from_env_str("de_DE"), Some(UiLocale::DeDe));
        assert_eq!(detect_locale_from_env_str("zh_CN.UTF-8"), Some(UiLocale::ZhCn));
        assert_eq!(detect_locale_from_env_str("ja_JP.UTF-8"), Some(UiLocale::JaJp));
        assert_eq!(detect_locale_from_env_str("C"), None);
        assert_eq!(detect_locale_from_env_str("POSIX"), None);
    }

    #[test]
    fn formats_parameterized_translations() {
        assert_eq!(
            tf(UiLocale::EnUs, "prefs.language_auto", &[("lang", "English (US)")]),
            "System (English (US))"
        );
        assert_eq!(t(UiLocale::EnUs, "missing.key.example"), "missing.key.example");
    }

    #[test]
    fn all_locale_catalogs_have_full_key_parity() {
        let base_keys: BTreeSet<&String> = catalog_for(UiLocale::PtBr).keys().collect();
        assert!(!base_keys.is_empty());

        for &locale in UiLocale::LANGUAGES {
            let keys: BTreeSet<&String> = catalog_for(locale).keys().collect();
            assert_eq!(
                keys,
                base_keys,
                "Locale {} catalog keys diverge from pt-BR",
                locale.code()
            );
        }
    }

    fn extract_placeholders(value: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = value;
        while let Some(start) = rest.find('{') {
            if let Some(end) = rest[start + 1..].find('}') {
                out.insert(rest[start + 1..start + 1 + end].to_string());
                rest = &rest[start + 1 + end + 1..];
            } else {
                break;
            }
        }
        out
    }

    #[test]
    fn all_locale_catalogs_preserve_placeholders() {
        let base = catalog_for(UiLocale::PtBr);
        for (key, base_val) in base {
            let expected = extract_placeholders(base_val);
            for &locale in UiLocale::LANGUAGES {
                let val = catalog_for(locale)
                    .get(key)
                    .expect("key parity already checked");
                let actual = extract_placeholders(val);
                assert_eq!(
                    actual,
                    expected,
                    "Placeholders for '{}' in {} differ from pt-BR",
                    key,
                    locale.code()
                );
            }
        }
    }
}
