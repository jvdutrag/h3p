//! App preferences (language, theme and menu bar icon), saved in a `key=value` file
//! in the user's config folder.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    System,
    English,
    PortugueseBr,
}

/// Effective UI language, already resolved from the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    PtBr,
}

impl Locale {
    /// Folder name under `lang/` (empty = original English texts).
    pub fn bundle(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::PtBr => "pt_BR",
        }
    }
}

impl Language {
    pub fn from_ui(i: i32) -> Self {
        match i {
            1 => Language::English,
            2 => Language::PortugueseBr,
            _ => Language::System,
        }
    }

    pub fn ui_index(self) -> i32 {
        match self {
            Language::System => 0,
            Language::English => 1,
            Language::PortugueseBr => 2,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Language::System => "system",
            Language::English => "en",
            Language::PortugueseBr => "pt_BR",
        }
    }

    pub fn resolve(self) -> Locale {
        match self {
            Language::English => Locale::En,
            Language::PortugueseBr => Locale::PtBr,
            Language::System => system_locale(),
        }
    }
}

fn system_locale() -> Locale {
    let preferred = sys_locale::get_locales().find_map(|l| {
        let base = l
            .split(['-', '_', '@'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match base.as_str() {
            "pt" => Some(Locale::PtBr),
            "en" => Some(Locale::En),
            _ => None,
        }
    });
    preferred.unwrap_or(Locale::En)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn from_ui(i: i32) -> Self {
        match i {
            1 => Theme::Light,
            2 => Theme::Dark,
            _ => Theme::System,
        }
    }

    pub fn ui_index(self) -> i32 {
        match self {
            Theme::System => 0,
            Theme::Light => 1,
            Theme::Dark => 2,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefs {
    pub language: Language,
    pub theme: Theme,
    pub show_tray_icon: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            language: Language::System,
            theme: Theme::System,
            show_tray_icon: true,
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("h3p").join("settings.conf"))
}

impl Prefs {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let mut prefs = Prefs::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match (key.trim(), value.trim()) {
                ("language", "en") => prefs.language = Language::English,
                ("language", "pt_BR") => prefs.language = Language::PortugueseBr,
                ("language", _) => prefs.language = Language::System,
                ("theme", "light") => prefs.theme = Theme::Light,
                ("theme", "dark") => prefs.theme = Theme::Dark,
                ("theme", _) => prefs.theme = Theme::System,
                ("show_tray_icon", v) => prefs.show_tray_icon = v != "false",
                _ => {}
            }
        }
        prefs
    }

    fn serialize(&self) -> String {
        format!(
            "language={}\ntheme={}\nshow_tray_icon={}\n",
            self.language.key(),
            self.theme.key(),
            self.show_tray_icon
        )
    }

    pub fn save(&self) {
        let Some(p) = path() else {
            return;
        };
        let result = p
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&p, self.serialize()));
        if let Err(e) = result {
            tracing::warn!("Failed to save preferences to {}: {e}", p.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_ignores_unknown_lines() {
        let prefs = Prefs {
            language: Language::PortugueseBr,
            theme: Theme::Dark,
            show_tray_icon: false,
        };
        assert_eq!(Prefs::parse(&prefs.serialize()), prefs);
        assert_eq!(Prefs::parse("garbage\nfoo=bar\n"), Prefs::default());
    }
}
