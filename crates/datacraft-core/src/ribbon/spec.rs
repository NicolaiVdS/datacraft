//! The ribbon specification data (phase 135 split for the file-size gate;
//! the Home and Export groups pushed the types module past 500 lines).

use std::sync::LazyLock;

use super::{ActionState, ContextualTab, RibbonAction, RibbonGroup, RibbonSpec, RibbonTab};

/// The Views group shared by Home and every contextual tab: the Access
/// split-button that owns the only mode-switch affordance (step 21.1).
fn views_group() -> RibbonGroup {
    RibbonGroup {
        id: "views",
        label: "Views",
        actions: vec![RibbonAction {
            id: "view_mode",
            label: "View",
            state: ActionState::Enabled,
        }],
    }
}

/// The Controls group of a designer's contextual tab (phase 135, step
/// 135.3; item M156): the Access toolbox lives in the Design tab, one
/// button per control kind, over the same `palette::TOOLBOX` table the
/// designer used to render as a side column.
fn controls_group() -> RibbonGroup {
    let action = |id: &'static str, label: &'static str| RibbonAction {
        id,
        label,
        state: ActionState::Enabled,
    };
    RibbonGroup {
        id: "controls",
        label: "Controls",
        actions: vec![
            action("toolbox_label", "Label"),
            action("toolbox_text_box", "Text Box"),
            action("toolbox_check_box", "Check Box"),
            action("toolbox_combo_box", "Combo Box"),
            action("toolbox_button", "Button"),
            action("toolbox_subform", "Subform"),
        ],
    }
}

/// One contextual tab carrying the shared Views group and, for the two
/// designer kinds, the Controls group.
fn contextual_tab(context: &'static str, id: &'static str, label: &'static str) -> ContextualTab {
    ContextualTab {
        context,
        tab: RibbonTab {
            id,
            label,
            groups: match context {
                "form" | "report" => vec![views_group(), controls_group()],
                _ => vec![views_group()],
            },
        },
    }
}

/// The ribbon specification of the current feature set.
pub static RIBBON: LazyLock<RibbonSpec> = LazyLock::new(|| RibbonSpec {
    tabs: vec![
        RibbonTab {
            id: "file",
            label: "File",
            // The File tab opens the full-page backstage (step 21.3, U7);
            // its flows live there, not in ribbon groups.
            groups: vec![],
        },
        RibbonTab {
            id: "home",
            label: "Home",
            groups: vec![
                RibbonGroup {
                    id: "view",
                    label: "View",
                    actions: vec![RibbonAction {
                        id: "toggle_nav_pane",
                        label: "Navigation Pane",
                        state: ActionState::Enabled,
                    }],
                },
                views_group(),
                RibbonGroup {
                    id: "clipboard",
                    label: "Clipboard",
                    actions: vec![
                        RibbonAction {
                            id: "copy",
                            label: "Copy",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "paste",
                            label: "Paste",
                            state: ActionState::Enabled,
                        },
                    ],
                },
                RibbonGroup {
                    id: "sort_filter",
                    label: "Sort & Filter",
                    actions: vec![
                        RibbonAction {
                            id: "sort_ascending",
                            label: "Ascending",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "sort_descending",
                            label: "Descending",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "filter_column",
                            label: "Filter",
                            state: ActionState::Enabled,
                        },
                    ],
                },
                RibbonGroup {
                    id: "records",
                    label: "Records",
                    actions: vec![RibbonAction {
                        id: "delete_record",
                        label: "Delete Record",
                        state: ActionState::Enabled,
                    }],
                },
                RibbonGroup {
                    id: "find",
                    label: "Find",
                    actions: vec![RibbonAction {
                        id: "find_replace",
                        label: "Find",
                        state: ActionState::Enabled,
                    }],
                },
            ],
        },
        RibbonTab {
            id: "create",
            label: "Create",
            groups: vec![
                RibbonGroup {
                    id: "tables",
                    label: "Tables",
                    actions: vec![
                        RibbonAction {
                            id: "table",
                            label: "Table",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "table_design",
                            label: "Table Design",
                            state: ActionState::Enabled,
                        },
                    ],
                },
                RibbonGroup {
                    id: "queries",
                    label: "Queries",
                    actions: vec![RibbonAction {
                        id: "query_design",
                        label: "Query Design",
                        state: ActionState::Enabled,
                    }],
                },
                RibbonGroup {
                    id: "forms",
                    label: "Forms",
                    actions: vec![RibbonAction {
                        id: "form_design",
                        label: "Form Design",
                        state: ActionState::Enabled,
                    }],
                },
                RibbonGroup {
                    id: "reports",
                    label: "Reports",
                    actions: vec![RibbonAction {
                        id: "report_design",
                        label: "Report Design",
                        state: ActionState::Enabled,
                    }],
                },
            ],
        },
        RibbonTab {
            id: "external_data",
            label: "External Data",
            groups: vec![
                RibbonGroup {
                    id: "import",
                    label: "Import & Link",
                    actions: vec![RibbonAction {
                        id: "import_file",
                        label: "New Data Source",
                        // The Import File window exists (step 58.1, item M50);
                        // the availability map gates the open source.
                        state: ActionState::Enabled,
                    }],
                },
                RibbonGroup {
                    id: "export",
                    label: "Export",
                    actions: vec![
                        RibbonAction {
                            id: "export_csv",
                            label: "Export CSV…",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "export_json",
                            label: "Export JSON…",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "export_xlsx",
                            label: "Export XLSX…",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "export_ods",
                            label: "Export ODS…",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "export_pdf",
                            label: "Export PDF…",
                            state: ActionState::Enabled,
                        },
                    ],
                },
            ],
        },
        RibbonTab {
            id: "database_tools",
            label: "Database Tools",
            groups: vec![
                RibbonGroup {
                    id: "relationships",
                    label: "Relationships",
                    actions: vec![RibbonAction {
                        id: "relationships",
                        label: "Relationships",
                        state: ActionState::Enabled,
                    }],
                },
                RibbonGroup {
                    id: "query_tools",
                    label: "Query Tools",
                    actions: vec![
                        RibbonAction {
                            id: "query_sql",
                            label: "SQL",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "query_expression",
                            label: "Expression",
                            state: ActionState::Enabled,
                        },
                    ],
                },
                RibbonGroup {
                    id: "analyze",
                    label: "Analyze",
                    actions: vec![RibbonAction {
                        id: "readiness",
                        label: "Migration Readiness",
                        state: ActionState::Enabled,
                    }],
                },
            ],
        },
    ],
    contextual_tabs: vec![
        contextual_tab("table", "table_tools", "Table Tools"),
        contextual_tab("query", "query_tools", "Query Tools"),
        contextual_tab("form", "form_tools", "Form Tools"),
        contextual_tab("report", "report_tools", "Report Tools"),
    ],
    quick_access: vec![
        RibbonAction {
            id: "save_design",
            label: "Save Design",
            state: ActionState::Enabled,
        },
        RibbonAction {
            id: "undo",
            label: "Undo",
            state: ActionState::Enabled,
        },
        RibbonAction {
            id: "redo",
            label: "Redo",
            state: ActionState::Enabled,
        },
    ],
});
