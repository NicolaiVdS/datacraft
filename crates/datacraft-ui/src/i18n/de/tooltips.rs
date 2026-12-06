//! German catalog: hover hints — the tooltip registry's sentences
//! (phase 75 — split from `ui_chrome.rs` for the file-size gate).

/// German translations; the English column is the key.
pub static TABLE: &[(&str, &str)] = &[
    (
        "Show or hide the navigation pane.",
        "Blenden Sie den Navigationsbereich ein oder aus.",
    ),
    (
        "Switch between Datasheet and Design view.",
        "Wechseln Sie zwischen Datenblatt- und Entwurfsansicht.",
    ),
    (
        "Copy the selection as tab-separated text.",
        "Kopieren Sie die Auswahl als tabgetrennten Text.",
    ),
    (
        "Paste the clipboard as rows into the datasheet.",
        "Fügen Sie die Zwischenablage als Zeilen in das Datenblatt ein.",
    ),
    (
        "Sort the datasheet ascending by the focused column.",
        "Sortieren Sie das Datenblatt nach der fokussierten Spalte aufsteigend.",
    ),
    (
        "Sort the datasheet descending by the focused column.",
        "Sortieren Sie das Datenblatt nach der fokussierten Spalte absteigend.",
    ),
    (
        "Filter the focused column by a criterion.",
        "Filtern Sie die fokussierte Spalte nach einem Kriterium.",
    ),
    (
        "Delete the focused record (asks first).",
        "Löschen Sie den fokussierten Datensatz (mit Rückfrage).",
    ),
    (
        "Find and replace text in the visible rows.",
        "Suchen und ersetzen Sie Text in den sichtbaren Zeilen.",
    ),
    (
        "Export the focused table to a CSV file.",
        "Exportieren Sie die fokussierte Tabelle in eine CSV-Datei.",
    ),
    (
        "Export the focused table to a JSON document (schema and rows).",
        "Exportieren Sie die fokussierte Tabelle in ein JSON-Dokument (Schema und Zeilen).",
    ),
    (
        "Export the focused table to an Excel workbook (xlsx).",
        "Exportieren Sie die fokussierte Tabelle in eine Excel-Arbeitsmappe (xlsx).",
    ),
    (
        "Export the focused table to an OpenDocument spreadsheet (ods).",
        "Exportieren Sie die fokussierte Tabelle in eine OpenDocument-Tabelle (ods).",
    ),
    (
        "Export the open report's print preview to a PDF file.",
        "Exportieren Sie die Druckvorschau des offenen Berichts in eine PDF-Datei.",
    ),
    ("Place a label.", "Platzieren Sie eine Bezeichnung."),
    ("Place a text box.", "Platzieren Sie ein Textfeld."),
    ("Place a check box.", "Platzieren Sie ein Kontrollkästchen."),
    ("Place a combo box.", "Platzieren Sie ein Kombinationsfeld."),
    (
        "Place a command button.",
        "Platzieren Sie eine Befehlsschaltfläche.",
    ),
    ("Place a subform.", "Platzieren Sie ein Unterformular."),
    (
        "Create a new table and open it in the datasheet.",
        "Erstellen Sie eine neue Tabelle und öffnen Sie sie im Datenblatt.",
    ),
    (
        "Create a new table and open its design view.",
        "Erstellen Sie eine neue Tabelle und öffnen Sie ihre Entwurfsansicht.",
    ),
    (
        "Create a new query and open the query designer.",
        "Erstellen Sie eine neue Abfrage und öffnen Sie den Abfrageentwurf.",
    ),
    (
        "Create a new form and open the form designer.",
        "Erstellen Sie ein neues Formular und öffnen Sie den Formularentwurf.",
    ),
    (
        "Create a new report and open the report designer.",
        "Erstellen Sie einen neuen Bericht und öffnen Sie den Berichtsentwurf.",
    ),
    (
        "Import a CSV or Excel file as a new table of the open database.",
        "Importieren Sie eine CSV- oder Excel-Datei als neue Tabelle der geöffneten Datenbank.",
    ),
    (
        "Show or hide the relationship mapper.",
        "Blenden Sie die Beziehungsübersicht ein oder aus.",
    ),
    ("Open the SQL window.", "Öffnen Sie das SQL-Fenster."),
    (
        "Open the expression window.",
        "Öffnen Sie das Ausdrucksfenster.",
    ),
    (
        "Aggregate the migration readiness of the open database.",
        "Fassen Sie die Migrationsbereitschaft der geöffneten Datenbank zusammen.",
    ),
    (
        "Submit the staged datasheet batch or save the design sidecar (.datacraft).",
        "Reichen Sie den wartenden Datenblatt-Stapel ein oder speichern Sie die Entwurfs-Begleitdatei (.datacraft).",
    ),
    (
        "Save the design sidecar (.datacraft).",
        "Speichern Sie die Entwurfs-Begleitdatei (.datacraft).",
    ),
    (
        "Undo the last row write (Ctrl+Z).",
        "Machen Sie die letzte Zeilenänderung rückgängig (Strg+Z).",
    ),
    (
        "Redo the last undone row write (Ctrl+Y).",
        "Stellen Sie die zuletzt rückgängig gemachte Zeilenänderung wieder her (Strg+Y).",
    ),
    (
        "Open the Open page to pick a database.",
        "Öffnen Sie die Seite Öffnen, um eine Datenbank auszuwählen.",
    ),
    (
        "Close the open database.",
        "Schließen Sie die geöffnete Datenbank.",
    ),
    (
        "Compact the open database into a fresh verified file.",
        "Komprimieren Sie die geöffnete Datenbank in eine neue, verifizierte Datei.",
    ),
    (
        "Open the Save page for the design sidecar and copies.",
        "Öffnen Sie die Seite Speichern für die Entwurfs-Begleitdatei und Kopien.",
    ),
    (
        "Choose the target file for the copy.",
        "Wählen Sie die Zieldatei für die Kopie.",
    ),
    (
        "Write a copy of the open database to the target path.",
        "Schreiben Sie eine Kopie der geöffneten Datenbank an den Zielpfad.",
    ),
    (
        "Protect the open database with a new password.",
        "Schützen Sie die geöffnete Datenbank mit einem neuen Kennwort.",
    ),
    (
        "Remove the database password.",
        "Entfernen Sie das Datenbankkennwort.",
    ),
    (
        "Load the design sidecar into the open database.",
        "Laden Sie die Entwurfs-Begleitdatei in die geöffnete Datenbank.",
    ),
    (
        "Choose the path for the new database.",
        "Wählen Sie den Pfad für die neue Datenbank.",
    ),
    (
        "Return to the kind choice with the selection kept.",
        "Kehren Sie zur Auswahl der Art zurück; die Auswahl bleibt erhalten.",
    ),
    (
        "Create the database from the selected choice and open it.",
        "Erstellen Sie die Datenbank aus der gewählten Auswahl und öffnen Sie sie.",
    ),
    (
        "Choose a database file to open.",
        "Wählen Sie eine Datenbankdatei zum Öffnen.",
    ),
    (
        "Open a folder of CSV tables (or a database inside it).",
        "Öffnen Sie einen Ordner mit CSV-Tabellen (oder eine darin liegende Datenbank).",
    ),
    (
        "Open the entered path or file:// URI.",
        "Öffnen Sie den eingegebenen Pfad oder die file://-URI.",
    ),
];
