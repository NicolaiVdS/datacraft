//! German catalog of the salvage window (phase 112, step 112.3; roadmap §10).
//! `Close` reuses the existing catalog entry.

pub(super) const TABLE: &[(&str, &str)] = &[
    ("Salvage database", "Datenbank retten"),
    ("Salvage Database…", "Datenbank retten…"),
    ("No salvage run yet", "Noch kein Rettungslauf"),
    ("{pages} pages scanned", "{pages} Seiten geprüft"),
    ("{rows} rows recovered", "{rows} Zeilen gerettet"),
    ("Rescued copy: {path}", "Gerettete Kopie: {path}"),
    (
        "Report only — the source was not changed",
        "Nur Bericht — die Quelle wurde nicht verändert",
    ),
    ("Damaged pages ({n})", "Beschädigte Seiten ({n})"),
    ("no damage found", "kein Schaden gefunden"),
    (
        "page {page} ({kind}): {reason}",
        "Seite {page} ({kind}): {reason}",
    ),
    (
        "the list is truncated — more damaged pages exist",
        "die Liste ist gekürzt — weitere beschädigte Seiten existieren",
    ),
    ("Recovered tables ({n})", "Gerettete Tabellen ({n})"),
    (
        "no table definition could be read",
        "keine Tabellendefinition konnte gelesen werden",
    ),
    (
        "{name}: {rows} rows, damaged pages {pages}",
        "{name}: {rows} Zeilen, beschädigte Seiten {pages}",
    ),
    ("row errors are truncated", "Zeilenfehler sind gekürzt"),
    ("data page", "Datenseite"),
    ("table definition", "Tabellendefinition"),
    ("index interior", "Index-Innenseite"),
    ("index leaf", "Index-Blatt"),
    ("usage map", "Belegungskarte"),
    ("access storage", "Access-Speicher"),
    ("unused page", "unbenutzte Seite"),
    ("unknown page", "unbekannte Seite"),
];
