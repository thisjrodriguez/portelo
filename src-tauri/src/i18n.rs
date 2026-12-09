//! Language of the few texts Rust shows itself (tray, popup titles). The
//! interface translates everything else.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Es,
    En,
}

impl Language {
    /// Language of a locale name such as `es_ES.UTF-8`, `en-GB` or `es`.
    pub fn from_locale(locale: &str) -> Option<Language> {
        let code = locale
            .split(['_', '-', '.', '@'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match code.as_str() {
            "es" => Some(Language::Es),
            "en" => Some(Language::En),
            _ => None,
        }
    }

    /// The desktop language, from the usual environment variables or, on
    /// Windows, from the user locale. Spanish and English are supported;
    /// anything else falls back to English.
    pub fn system() -> Language {
        if let Some(language) = Self::from_env(|name| std::env::var(name).ok()) {
            return language;
        }
        #[cfg(windows)]
        {
            // Windows sets no LANG-style variables, so ask the system locale.
            let mut name = [0u16; 85];
            let length =
                unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut name) };
            if length > 0 {
                let name = String::from_utf16_lossy(&name[..length as usize]);
                if let Some(language) = Self::from_locale(&name) {
                    return language;
                }
            }
        }
        Language::En
    }

    fn from_env(var: impl Fn(&str) -> Option<String>) -> Option<Language> {
        for name in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            let Some(value) = var(name).filter(|v| !v.is_empty()) else {
                continue;
            };
            // LANGUAGE is a priority list such as "es:en".
            for locale in value.split(':') {
                if let Some(language) = Self::from_locale(locale) {
                    return Some(language);
                }
            }
            // A set variable with another language ("fr_FR", "C") decides.
            return Some(Language::En);
        }
        None
    }
}

/// Fixed texts shown by Rust.
pub struct Texts {
    pub do_not_disturb: &'static str,
    pub show: &'static str,
    pub quit: &'static str,
    /// Names the opener of a popup that has no page of its own yet.
    pub popup_of: &'static str,
    pub a_service: &'static str,
    pub not_secure: &'static str,
    /// The macOS "Go" menu, which carries the keyboard shortcuts.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub menu: MenuTexts,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct MenuTexts {
    pub go: &'static str,
    pub workspace: &'static str,
    pub next_service: &'static str,
    pub previous_service: &'static str,
    pub reload: &'static str,
    pub find: &'static str,
    pub quick_switch: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub zoom_reset: &'static str,
    pub back: &'static str,
    pub forward: &'static str,
}

pub fn texts(language: Language) -> &'static Texts {
    match language {
        Language::Es => &Texts {
            do_not_disturb: "No molestar",
            show: "Mostrar Portelo",
            quit: "Salir",
            popup_of: "Ventana emergente de",
            a_service: "un servicio",
            not_secure: "no seguro",
            menu: MenuTexts {
                go: "Ir",
                workspace: "Espacio",
                next_service: "Servicio siguiente",
                previous_service: "Servicio anterior",
                reload: "Recargar",
                find: "Buscar en la página",
                quick_switch: "Ir a un servicio…",
                zoom_in: "Ampliar",
                zoom_out: "Reducir",
                zoom_reset: "Tamaño real",
                back: "Atrás",
                forward: "Adelante",
            },
        },
        Language::En => &Texts {
            do_not_disturb: "Do not disturb",
            show: "Show Portelo",
            quit: "Quit",
            popup_of: "Popup window of",
            a_service: "a service",
            not_secure: "not secure",
            menu: MenuTexts {
                go: "Go",
                workspace: "Workspace",
                next_service: "Next service",
                previous_service: "Previous service",
                reload: "Reload",
                find: "Find in page",
                quick_switch: "Go to a service…",
                zoom_in: "Zoom in",
                zoom_out: "Zoom out",
                zoom_reset: "Actual size",
                back: "Back",
                forward: "Forward",
            },
        },
    }
}

/// "1 unread message", "3 mensajes sin leer"…
pub fn unread_messages(language: Language, count: u32) -> String {
    match (language, count) {
        (Language::Es, 1) => "1 mensaje sin leer".to_string(),
        (Language::Es, n) => format!("{n} mensajes sin leer"),
        (Language::En, 1) => "1 unread message".to_string(),
        (Language::En, n) => format!("{n} unread messages"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_locale_names() {
        assert_eq!(Language::from_locale("es_ES.UTF-8"), Some(Language::Es));
        assert_eq!(Language::from_locale("en-GB"), Some(Language::En));
        assert_eq!(Language::from_locale("ES"), Some(Language::Es));
        assert_eq!(Language::from_locale("fr_FR"), None);
        assert_eq!(Language::from_locale("C"), None);
    }

    #[test]
    fn picks_the_desktop_language() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(
            Language::from_env(env(&[("LANG", "es_ES.UTF-8")])),
            Some(Language::Es)
        );
        assert_eq!(
            Language::from_env(env(&[("LANGUAGE", "fr:es"), ("LANG", "en_US")])),
            Some(Language::Es)
        );
        assert_eq!(
            Language::from_env(env(&[("LC_ALL", "en_US.UTF-8"), ("LANG", "es_ES")])),
            Some(Language::En)
        );
        assert_eq!(
            Language::from_env(env(&[("LANGUAGE", ""), ("LANG", "C")])),
            Some(Language::En)
        );
        assert_eq!(Language::from_env(env(&[])), None);
    }

    #[test]
    fn counts_unread_messages() {
        assert_eq!(unread_messages(Language::Es, 1), "1 mensaje sin leer");
        assert_eq!(unread_messages(Language::En, 4), "4 unread messages");
        assert_eq!(texts(Language::En).quit, "Quit");
    }
}
