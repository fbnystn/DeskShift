//! English and German texts. Keys are the English texts; German is used when the system language starts with "de".
//! `{name}`-style placeholders are filled in by the caller.

use std::collections::HashMap;

/// (English, German)
const STRINGS: &[(&str, &str)] = &[
    ("Reconnect", "Neu verbinden"),
    ("Sit", "Sitzen"),
    ("Stand", "Stehen"),
    ("Up", "Hoch"),
    ("Down", "Runter"),
    ("Stop", "Stopp"),
    ("Automatic switching", "Automatischer Wechsel"),
    ("Sitting: {n} min", "Sitzen: {n} min"),
    ("Standing: {n} min", "Stehen: {n} min"),
    ("Notify before:", "Vorwarnung:"),
    ("Postpone by:", "Verschieben um:"),
    ("Postpone as often as you like", "Beliebig oft verschieben"),
    ("Save a sitting and a standing height first", "Erst Sitz- und Stehhöhe speichern"),
    ("Save positions:", "Positionen speichern:"),
    ("Computer", "Computer"),
    ("Desk", "Tisch"),
    ("The desk and this computer have different heights", "Tisch und Computer haben verschiedene Höhen"),
    ("No heights are saved in the desk yet", "Im Tisch sind noch keine Höhen gespeichert"),
    ("Overwrite heights in the desk", "Im Tisch überschreiben"),
    ("Keep heights in the desk", "Im Tisch behalten"),
    ("Copy heights to the desk", "In den Tisch übertragen"),
    ("empty", "leer"),
    ("This desk’s saved positions cannot be read", "Die Positionen dieses Tisches lassen sich nicht auslesen"),
    ("Not saved: in the desk, the lowest position is sitting and the highest is standing", "Nicht gespeichert: Im Tisch gilt die niedrigste Position als Sitzen und die höchste als Stehen"),
    ("Quit", "Beenden"),
    ("Start at login", "Beim Anmelden starten"),
    ("Start DeskShift automatically when you log in?", "DeskShift beim Anmelden automatisch starten?"),
    ("Yes", "Ja"),
    ("No", "Nein"),
    ("Forget desk", "Tisch entkoppeln"),
    ("Saved", "Gespeichert ✓"),
    ("Really forget the desk?", "Wirklich entkoppeln?"),
    ("Hold the Bluetooth button on the desk until it blinks", "Bluetooth-Taste am Tisch gedrückt halten, bis sie blinkt"),
    ("Open DeskShift", "DeskShift öffnen"),
    ("Save current height as {name}", "Aktuelle Höhe als {name} speichern"),
    ("Press and hold", "Gedrückt halten"),
    ("{name} height in cm", "Höhe für {name} in cm"),
    ("Download version {version}", "Version {version} herunterladen"),
    ("Version {version} is available. Click to download it.", "Version {version} ist verfügbar. Zum Herunterladen klicken."),
    ("Desk moves to {target} in {seconds} s", "In {seconds} s fährt der Tisch auf {target}"),
    ("The desk hit an obstacle and stopped. Clear the path before you move it again.", "Der Tisch ist auf ein Hindernis gestoßen und hat angehalten. Mach den Weg frei, bevor du ihn wieder fährst."),
    ("The desk reported an error and stopped ({code})", "Der Tisch hat einen Fehler gemeldet und angehalten ({code})"),
    ("Move now", "Jetzt fahren"),
    ("Next switch: {target} at {time} (in {minutes} min)", "Nächster Wechsel: {target} um {time} (in {minutes} min)"),
    ("Click to move now or later", "Klicken, um jetzt oder später zu fahren"),
    ("Move later", "Später verstellen"),
    ("Can’t postpone again", "Kein weiteres Verschieben"),
    ("Starting Bluetooth …", "Bluetooth startet …"),
    ("Looking for desk …", "Suche Schreibtisch …"),
    ("Connecting to desk …", "Verbinde mit Schreibtisch …"),
    ("Allow Bluetooth in System Settings under Privacy & Security", "Bluetooth in den Systemeinstellungen unter „Datenschutz & Sicherheit“ erlauben"),
    ("Bluetooth is turned off", "Bluetooth ist ausgeschaltet"),
    ("Bluetooth is not available", "Bluetooth nicht verfügbar"),
    ("Disconnected", "Verbindung getrennt"),
    ("Hold the Bluetooth button on the desk, then reconnect", "Bluetooth-Taste am Tisch gedrückt halten, dann neu verbinden"),
    ("The desk does not answer. Remove it in the Bluetooth settings and pair it again.", "Tisch antwortet nicht. In den Bluetooth-Einstellungen entfernen und neu koppeln."),
    ("Connected", "Verbunden"),
    ("Paused while you are away", "Pausiert, solange du weg bist"),
    ("Automatic switching needs idle detection, which is not available here", "Automatischer Wechsel braucht eine Leerlauferkennung, die hier nicht verfügbar ist"),
];

fn german() -> bool {
    static GERMAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *GERMAN.get_or_init(|| sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("de")))
}

pub fn t(key: &'static str) -> &'static str {
    lookup(key, german())
}

/// All texts in the system language, keyed by the English text, for the web UI.
pub fn all() -> HashMap<&'static str, &'static str> {
    STRINGS.iter().map(|(en, _)| (*en, t(en))).collect()
}

fn lookup(key: &'static str, german: bool) -> &'static str {
    match STRINGS.iter().find(|(en, _)| *en == key) {
        Some((_, de)) if german => de,
        _ => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_german() {
        for (en, de) in STRINGS {
            assert!(!de.is_empty(), "{en}");
            assert_eq!(en.matches('{').count(), de.matches('{').count(), "placeholders in {en}");
        }
    }

    #[test]
    fn lookup_by_language() {
        assert_eq!(lookup("Sit", true), "Sitzen");
        assert_eq!(lookup("Sit", false), "Sit");
    }

    #[test]
    fn unknown_key_falls_back_to_itself() {
        assert_eq!(lookup("Not translated", true), "Not translated");
    }

    #[test]
    fn all_covers_every_key() {
        assert_eq!(all().len(), STRINGS.len());
    }
}
