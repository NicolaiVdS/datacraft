//! German catalog: the phase-135 ribbon additions (Home data-work groups,
//! External Data Export group, designer Controls group and their
//! disabled-reason hints). Split from `ui_chrome.rs` for the file-size
//! gate, like `tooltips.rs` before it.

/// German translations; the English column is the key.
pub static TABLE: &[(&str, &str)] = &[
    ("Ascending", "Aufsteigend"),
    ("Clipboard", "Zwischenablage"),
    ("Controls", "Steuerelemente"),
    ("Copy", "Kopieren"),
    ("Descending", "Absteigend"),
    ("Export", "Exportieren"),
    ("Paste", "Einfügen"),
    ("Records", "Datensätze"),
    ("Sort & Filter", "Sortieren und filtern"),
    (
        "Load all rows before using the clipboard on this table.",
        "Laden Sie zuerst alle Zeilen, bevor Sie die Zwischenablage für diese Tabelle verwenden.",
    ),
    (
        "The datasheet is not loaded yet.",
        "Das Datenblatt ist noch nicht geladen.",
    ),
    (
        "Open a form or report in Design view first.",
        "Öffnen Sie zuerst ein Formular oder einen Bericht in der Entwurfsansicht.",
    ),
    (
        "Open a report in Print Preview first.",
        "Öffnen Sie zuerst einen Bericht in der Druckvorschau.",
    ),
    (
        "Open a table in Datasheet view first.",
        "Öffnen Sie zuerst eine Tabelle in der Datenblattansicht.",
    ),
];
