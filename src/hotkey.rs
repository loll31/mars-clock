//! Raccourci clavier global qui affiche ou cache l'horloge, modifiable dans
//! les réglages.

use crate::i18n::tr;
use eframe::egui::{Key, Modifiers};
use global_hotkey::hotkey::{Code, HotKey, Modifiers as Mods};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::atomic::{AtomicU32, Ordering};

const MAC: bool = cfg!(target_os = "macos");

/// Combinaison de touches, telle qu'elle est mémorisée.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Shortcut {
    ctrl: bool,
    alt: bool,
    shift: bool,
    /// Touche Commande (macOS).
    cmd: bool,
    /// Touche enregistrée auprès du système (nom W3C : « KeyR », « Digit1 »…).
    code: String,
    /// Touche affichée : diffère de `code` sous macOS si le clavier n'est pas QWERTY.
    label: String,
}

impl Default for Shortcut {
    /// Ctrl+Alt+R, ou ⌃⌥⌘R sous macOS, où ⌃⌥ + lettre est pris par les
    /// gestionnaires de fenêtres (Magnet utilise ⌃⌥R).
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            cmd: MAC,
            code: "KeyR".into(),
            label: "R".into(),
        }
    }
}

impl Shortcut {
    /// Combinaison frappée, ou `None` si elle ne convient pas : il faut une
    /// lettre, un chiffre ou F1–F12, avec au moins deux touches de modification
    /// dont Ctrl ou Commande (sinon on volerait Ctrl+C à toutes les applications).
    pub fn from_press(m: Modifiers, key: Key, physical: Option<Key>) -> Option<Self> {
        let cmd = MAC && m.mac_cmd;
        let count = [m.ctrl, m.alt, m.shift, cmd].iter().filter(|&&b| b).count();
        if count < 2 || !(m.ctrl || cmd) {
            return None;
        }
        // Rangée des chiffres en AZERTY : « & » n'est pas utilisable, « 1 » l'est.
        let shown = [Some(key), physical].into_iter().flatten().find(|&k| is_main_key(k))?;
        // global-hotkey attend une position de touche sous macOS, un caractère sous Windows.
        let registered = if MAC { physical.unwrap_or(shown) } else { shown };
        Some(Self {
            ctrl: m.ctrl,
            alt: m.alt,
            shift: m.shift,
            cmd,
            code: code_name(registered)?,
            label: shown.name().into(),
        })
    }

    /// Libellé des menus et de l'aide : « Ctrl+Alt+R », « ⌃⌥⌘R ».
    pub fn label(&self) -> String {
        if MAC {
            self.join(["⌃", "⌥", "⇧", "⌘"])
        } else {
            self.spelled()
        }
    }

    /// Libellé en toutes lettres (la police d'egui n'a pas les symboles ⌃ et ⌥).
    pub fn spelled(&self) -> String {
        let alt = if MAC { "Option+" } else { "Alt+" };
        self.join([tr().key_ctrl, alt, tr().key_shift, "Cmd+"])
    }

    fn join(&self, names: [&str; 4]) -> String {
        let mut s = String::new();
        for (on, name) in [self.ctrl, self.alt, self.shift, self.cmd].into_iter().zip(names) {
            if on {
                s += name;
            }
        }
        s + &self.label
    }

    fn to_hotkey(&self) -> Option<HotKey> {
        let mut mods = Mods::empty();
        for (on, m) in [
            (self.ctrl, Mods::CONTROL),
            (self.alt, Mods::ALT),
            (self.shift, Mods::SHIFT),
            (self.cmd, Mods::META),
        ] {
            if on {
                mods |= m;
            }
        }
        Some(HotKey::new(Some(mods), self.code.parse::<Code>().ok()?))
    }
}

fn is_main_key(k: Key) -> bool {
    let name = k.name();
    let mut chars = name.chars();
    match (chars.next(), chars.as_str()) {
        (Some(c), "") => c.is_ascii_uppercase() || c.is_ascii_digit(),
        (Some('F'), n) => n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)),
        _ => false,
    }
}

/// Nom W3C de la touche.
fn code_name(k: Key) -> Option<String> {
    if is_main_key(k) {
        let name = k.name();
        return Some(match name.as_bytes() {
            [b'0'..=b'9'] => format!("Digit{name}"),
            [_] => format!("Key{name}"),
            _ => name.to_string(),
        });
    }
    // Positions occupées par des lettres sur d'autres claviers (M en AZERTY…).
    let code = match k {
        Key::Semicolon => "Semicolon",
        Key::Comma => "Comma",
        Key::Period => "Period",
        Key::Slash => "Slash",
        Key::Backslash => "Backslash",
        Key::Quote => "Quote",
        Key::Minus => "Minus",
        Key::Equals => "Equal",
        Key::Backtick => "Backquote",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        _ => return None,
    };
    Some(code.into())
}

/// Identifiant du raccourci actif (0 : aucun), lu par le gestionnaire d'événements.
static ACTIVE_ID: AtomicU32 = AtomicU32::new(0);

/// Enregistrement du raccourci auprès du système (fil principal seulement).
pub struct Registrar {
    manager: GlobalHotKeyManager,
    active: Option<HotKey>,
}

impl Registrar {
    pub fn new(on_press: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let manager = GlobalHotKeyManager::new().ok()?;
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed && e.id == ACTIVE_ID.load(Ordering::Relaxed) {
                on_press();
            }
        }));
        Some(Self { manager, active: None })
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Remplace le raccourci actif ; `false` si le système le refuse (déjà
    /// pris) : plus aucun raccourci n'est alors actif.
    pub fn set(&mut self, shortcut: &Shortcut) -> bool {
        self.clear();
        let Some(hotkey) = shortcut.to_hotkey() else {
            return false;
        };
        if self.manager.register(hotkey).is_err() {
            return false;
        }
        ACTIVE_ID.store(hotkey.id(), Ordering::Relaxed);
        self.active = Some(hotkey);
        true
    }

    pub fn clear(&mut self) {
        ACTIVE_ID.store(0, Ordering::Relaxed);
        if let Some(h) = self.active.take() {
            let _ = self.manager.unregister(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(ctrl: bool, alt: bool, shift: bool) -> Modifiers {
        Modifiers { ctrl, alt, shift, mac_cmd: false, command: ctrl && !MAC }
    }

    #[test]
    fn default_is_registrable() {
        let h = Shortcut::default().to_hotkey().unwrap();
        assert_eq!(h.key, Code::KeyR);
        assert_eq!(h.mods.contains(Mods::META), MAC);
    }

    #[test]
    fn rejects_weak_combinations() {
        let r = |m, k| Shortcut::from_press(m, k, Some(k));
        assert!(r(mods(false, false, false), Key::R).is_none());
        assert!(r(mods(true, false, false), Key::C).is_none()); // Ctrl+C
        assert!(r(mods(false, true, true), Key::R).is_none()); // ni Ctrl ni Commande
        assert!(r(mods(true, true, false), Key::Space).is_none());
        assert!(r(mods(true, true, false), Key::R).is_some());
        assert!(r(mods(true, false, true), Key::F12).is_some());
    }

    /// AZERTY : la touche marquée A est à la place du Q, M à celle du « ; ».
    #[test]
    fn azerty_keys() {
        let m = mods(true, true, false);
        let a = Shortcut::from_press(m, Key::A, Some(Key::Q)).unwrap();
        assert_eq!(a.label, "A");
        assert_eq!(a.code, if MAC { "KeyQ" } else { "KeyA" });
        let m_key = Shortcut::from_press(m, Key::M, Some(Key::Semicolon)).unwrap();
        assert_eq!(m_key.label, "M");
        assert_eq!(m_key.code, if MAC { "Semicolon" } else { "KeyM" });
        let six = Shortcut::from_press(m, Key::Minus, Some(Key::Num6)).unwrap();
        assert_eq!((six.label.as_str(), six.code.as_str()), ("6", "Digit6"));
    }

    #[test]
    fn codes_are_known() {
        for &k in Key::ALL {
            if let Some(code) = code_name(k) {
                assert!(code.parse::<Code>().is_ok(), "{code}");
            }
        }
    }
}
