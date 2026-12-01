use serde::{Deserialize, Serialize};

/// Supported UI locales for externalized FerrumDB strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiLocale {
    #[default]
    PtBr,
    EnUs,
}

impl UiLocale {
    pub fn code(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::EnUs => "en-US",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PtBr => "Português (BR)",
            Self::EnUs => "English (US)",
        }
    }

    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en-us") || code.eq_ignore_ascii_case("en") {
            Self::EnUs
        } else {
            Self::PtBr
        }
    }
}

/// Externalized UI translation lookup.
pub fn translate(locale: UiLocale, key: &str) -> &'static str {
    match (locale, key) {
        (UiLocale::PtBr, "menu.file") => "Arquivo",
        (UiLocale::EnUs, "menu.file") => "File",
        (UiLocale::PtBr, "menu.edit") => "Editar",
        (UiLocale::EnUs, "menu.edit") => "Edit",
        (UiLocale::PtBr, "menu.sql") => "SQL",
        (UiLocale::EnUs, "menu.sql") => "SQL",
        (UiLocale::PtBr, "menu.window") => "Janela",
        (UiLocale::EnUs, "menu.window") => "Window",
        (UiLocale::PtBr, "menu.help") => "Ajuda",
        (UiLocale::EnUs, "menu.help") => "Help",
        (UiLocale::PtBr, "prefs.title") => "Preferências",
        (UiLocale::EnUs, "prefs.title") => "Preferences",
        (UiLocale::PtBr, "prefs.save") => "Salvar",
        (UiLocale::EnUs, "prefs.save") => "Save",
        (UiLocale::PtBr, "prefs.cancel") => "Cancelar",
        (UiLocale::EnUs, "prefs.cancel") => "Cancel",
        (UiLocale::PtBr, "tasks.title") => "Tarefas",
        (UiLocale::EnUs, "tasks.title") => "Tasks",
        (UiLocale::PtBr, "sessions.title") => "Sessões",
        (UiLocale::EnUs, "sessions.title") => "Sessions",
        (_, _) => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_translations_for_pt_br_and_en_us() {
        assert_eq!(translate(UiLocale::PtBr, "prefs.title"), "Preferências");
        assert_eq!(translate(UiLocale::EnUs, "prefs.title"), "Preferences");
        assert_eq!(UiLocale::from_code("en-US"), UiLocale::EnUs);
    }
}
