//! Ribbon specification (step 5.2, item H18; ARCHITECTURE §5).
//!
//! Static data: tabs, groups, actions. The UI renders buttons from this
//! spec and maps enabled actions onto commands; disabled actions declare
//! the phase that lands them. Test ids compose per the §5 convention:
//! `ribbon.<tab>.<group>.<action>`.

use std::sync::LazyLock;

/// Whether an action dispatches now or arrives with a later phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionState {
    /// The UI maps this action to a command today.
    Enabled,
    /// Rendered disabled with a tooltip naming the phase.
    DisabledIn {
        /// Phase that lands the action, e.g. `"Phase 6"`.
        phase: &'static str,
    },
    /// A planned feature: rendered disabled with an honest planned-state
    /// reason and no phase claim (step 41.5, item M49).
    Planned,
}

/// One ribbon action (a button).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RibbonAction {
    /// Stable snake_case id within its group.
    pub id: &'static str,
    /// Button label.
    pub label: &'static str,
    /// Dispatchability.
    pub state: ActionState,
}

/// One ribbon group (visually separated cluster).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RibbonGroup {
    /// Stable snake_case id within its tab.
    pub id: &'static str,
    /// Group caption.
    pub label: &'static str,
    /// Actions in render order.
    pub actions: Vec<RibbonAction>,
}

/// One ribbon tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RibbonTab {
    /// Stable snake_case id.
    pub id: &'static str,
    /// Tab caption.
    pub label: &'static str,
    /// Groups in render order.
    pub groups: Vec<RibbonGroup>,
}

/// One contextual tab (step 21.1, item U5): rendered after the base tabs
/// while a tab of the matching object kind is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextualTab {
    /// Object-kind slug the tab belongs to (`"table"`, `"query"`, …).
    pub context: &'static str,
    /// The tab itself.
    pub tab: RibbonTab,
}

/// The static ribbon specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RibbonSpec {
    /// Base tabs in render order (File first, like Access).
    pub tabs: Vec<RibbonTab>,
    /// Contextual tabs, appended after `tabs` while their kind is active.
    pub contextual_tabs: Vec<ContextualTab>,
    /// Quick Access Toolbar entries in render order (step 21.2, item U6).
    /// Entries reuse ribbon action ids so both surfaces dispatch through the
    /// same mapping.
    pub quick_access: Vec<RibbonAction>,
}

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
            action("toolbox.label", "Label"),
            action("toolbox.text_box", "Text Box"),
            action("toolbox.check_box", "Check Box"),
            action("toolbox.combo_box", "Combo Box"),
            action("toolbox.button", "Button"),
            action("toolbox.subform", "Subform"),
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
                            id: "remove_sort",
                            label: "Remove Sort",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "filter_column",
                            label: "Filter",
                            state: ActionState::Enabled,
                        },
                        RibbonAction {
                            id: "clear_filters",
                            label: "Clear Filters",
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

/// The shared ribbon specification.
pub fn ribbon_spec() -> &'static RibbonSpec {
    &RIBBON
}

/// Tabs to render for the active object kind: the base tabs followed by
/// the matching contextual tab, if the kind has one (step 21.1, item U5).
/// The contextual tab id serving an object kind, per the spec
/// (step 47.1, M58) — `None` when the kind has no contextual tab.
pub fn contextual_tab_id(kind: &str) -> Option<&'static str> {
    ribbon_spec()
        .contextual_tabs
        .iter()
        .find(|entry| entry.context == kind)
        .map(|entry| entry.tab.id)
}

pub fn rendered_tabs(active_kind: Option<&str>) -> Vec<&'static RibbonTab> {
    let spec = ribbon_spec();
    let mut tabs: Vec<&'static RibbonTab> = spec.tabs.iter().collect();
    if let Some(kind) = active_kind {
        tabs.extend(
            spec.contextual_tabs
                .iter()
                .filter(|entry| entry.context == kind)
                .map(|entry| &entry.tab),
        );
    }
    tabs
}

/// The overflow decision for one ribbon group row (step 88.1, item M98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupFit {
    /// Groups that stay in the row: a prefix, in render order.
    pub visible: usize,
    /// Groups collapsed into the overflow menu: the remaining suffix.
    pub overflow: usize,
}

/// Ribbon group-overflow policy (step 88.1, item M98; the H52 precedent
/// of layout math living in core): whole groups never split — the row
/// keeps the longest prefix of groups whose natural widths fit the
/// available width, and everything else collapses into the overflow
/// menu. The overflow control's width is reserved *before* any group so
/// the entry point for hidden commands never disappears itself, and no
/// command ever leaves the window silently.
///
/// `available` is the row width available for group content *and* the
/// control (the caller subtracts per-element chrome such as separators
/// first); `spacing` is the gap between consecutive elements and
/// `overflow_width` the painted width of the control. Total: even a row
/// too narrow for the control answers a plan instead of hiding it.
pub fn fit_groups(
    group_widths: &[f32],
    available: f32,
    spacing: f32,
    overflow_width: f32,
) -> GroupFit {
    let count = group_widths.len();
    let prefix_width = |count: usize| -> f32 {
        group_widths
            .iter()
            .take(count)
            .enumerate()
            .map(
                |(index, width)| {
                    if index == 0 { *width } else { spacing + width }
                },
            )
            .sum()
    };
    if prefix_width(count) <= available {
        return GroupFit {
            visible: count,
            overflow: 0,
        };
    }
    for visible in (0..count).rev() {
        if prefix_width(visible) + spacing + overflow_width <= available {
            return GroupFit {
                visible,
                overflow: count - visible,
            };
        }
    }
    GroupFit {
        visible: 0,
        overflow: count,
    }
}

#[cfg(test)]
mod spec_tests {
    use super::*;

    fn group_ids(tab_id: &str) -> Vec<&'static str> {
        ribbon_spec()
            .tabs
            .iter()
            .find(|tab| tab.id == tab_id)
            .expect("tab in the spec")
            .groups
            .iter()
            .map(|group| group.id)
            .collect()
    }

    fn action_ids(tab_id: &str, group_id: &str) -> Vec<&'static str> {
        ribbon_spec()
            .tabs
            .iter()
            .find(|tab| tab.id == tab_id)
            .expect("tab in the spec")
            .groups
            .iter()
            .find(|group| group.id == group_id)
            .expect("group in the spec")
            .actions
            .iter()
            .map(|action| action.id)
            .collect()
    }

    fn action_ids_in(tab: &RibbonTab, group_id: &str) -> Vec<&'static str> {
        tab.groups
            .iter()
            .find(|group| group.id == group_id)
            .expect("group in the spec")
            .actions
            .iter()
            .map(|action| action.id)
            .collect()
    }

    /// Home is the working tab (phase 135, step 135.2; item M155): the
    /// data work sits here, not only in the column-header menus.
    #[test]
    fn home_carries_the_data_work_groups() {
        assert_eq!(
            group_ids("home"),
            vec!["view", "views", "sort_filter", "records", "find"]
        );
        assert_eq!(
            action_ids("home", "sort_filter"),
            vec![
                "sort_ascending",
                "sort_descending",
                "remove_sort",
                "filter_column",
                "clear_filters"
            ]
        );
        assert_eq!(action_ids("home", "records"), vec!["delete_record"]);
        assert_eq!(action_ids("home", "find"), vec!["find_replace"]);
    }

    /// Export sits on External Data where Access keeps it (phase 135,
    /// step 135.4; item M157) — one action per format, no hidden default.
    #[test]
    fn external_data_carries_the_export_group() {
        assert_eq!(group_ids("external_data"), vec!["import", "export"]);
        assert_eq!(
            action_ids("external_data", "export"),
            vec![
                "export_csv",
                "export_json",
                "export_xlsx",
                "export_ods",
                "export_pdf"
            ]
        );
    }

    /// The designer's contextual tab carries the toolbox (phase 135, step
    /// 135.3; item M156) — the design tools sit in the tab, not only in the
    /// side column.
    #[test]
    fn the_designer_contextual_tabs_carry_the_controls_group() {
        for entry in &ribbon_spec().contextual_tabs {
            let ids: Vec<&str> = entry.tab.groups.iter().map(|group| group.id).collect();
            if matches!(entry.context, "form" | "report") {
                assert_eq!(ids, vec!["views", "controls"], "{}", entry.tab.id);
                assert_eq!(
                    action_ids_in(&entry.tab, "controls"),
                    vec![
                        "toolbox.label",
                        "toolbox.text_box",
                        "toolbox.check_box",
                        "toolbox.combo_box",
                        "toolbox.button",
                        "toolbox.subform"
                    ]
                );
            } else {
                assert_eq!(ids, vec!["views"], "{}", entry.tab.id);
            }
        }
    }

    /// The duplicate "Queries" caption is gone (phase 135, step 135.5;
    /// item L76): the database tools group names what it carries.
    #[test]
    fn no_two_visible_groups_share_a_caption() {
        for tab in &ribbon_spec().tabs {
            let mut labels: Vec<&str> = tab.groups.iter().map(|group| group.label).collect();
            labels.sort_unstable();
            let before = labels.len();
            labels.dedup();
            assert_eq!(before, labels.len(), "duplicate group caption in {tab:?}");
        }
    }
}

#[cfg(test)]
mod overflow_tests {
    use super::*;

    fn widths() -> Vec<f32> {
        vec![120.0, 150.0, 130.0, 110.0]
    }

    /// Every group fits: nothing collapses and the UI paints no overflow
    /// control at all (an empty overflow entry point would be noise).
    #[test]
    fn all_groups_stay_visible_when_they_fit() {
        let fit = fit_groups(&widths(), 600.0, 8.0, 40.0);
        assert_eq!(
            fit,
            GroupFit {
                visible: 4,
                overflow: 0
            }
        );
    }

    /// A boundary fit still counts as visible (the row uses the full
    /// width before anything collapses).
    #[test]
    fn an_exact_fit_counts_as_visible() {
        let fit = fit_groups(&[100.0, 100.0], 208.0, 8.0, 40.0);
        assert_eq!(
            fit,
            GroupFit {
                visible: 2,
                overflow: 0
            }
        );
    }

    /// Groups never split: the row keeps the longest prefix of whole
    /// groups that fits beside the reserved overflow control, and the
    /// rest collapses into the menu (M98, Access convention).
    #[test]
    fn whole_groups_collapse_into_the_overflow_menu() {
        // 120 + 8 + 150 = 278; beside the control (8 + 40) exactly 326 <= 330,
        // while a third group would cross the row.
        let fit = fit_groups(&widths(), 330.0, 8.0, 40.0);
        assert_eq!(
            fit,
            GroupFit {
                visible: 2,
                overflow: 2
            }
        );
    }

    /// The overflow control's width is reserved before any group: a row
    /// that could show one wide group without the control must still
    /// collapse it so the entry point for hidden commands never
    /// disappears itself (M98 policy).
    #[test]
    fn the_overflow_control_width_is_reserved_before_any_group() {
        let fit = fit_groups(&[300.0, 300.0], 320.0, 8.0, 40.0);
        assert_eq!(
            fit,
            GroupFit {
                visible: 0,
                overflow: 2
            }
        );
    }

    /// A single group wider than the whole row collapses alone; the
    /// overflow control stays the only visible entry point.
    #[test]
    fn a_single_group_wider_than_the_row_collapses_alone() {
        let fit = fit_groups(&[500.0], 300.0, 8.0, 40.0);
        assert_eq!(
            fit,
            GroupFit {
                visible: 0,
                overflow: 1
            }
        );
    }

    /// Degenerate rows stay total: no groups means an empty plan, and a
    /// row too narrow for even the control still answers a plan (the
    /// UI paints the control as best it can rather than hiding it).
    #[test]
    fn degenerate_rows_stay_total() {
        assert_eq!(
            fit_groups(&[], 100.0, 8.0, 40.0),
            GroupFit {
                visible: 0,
                overflow: 0
            }
        );
        assert_eq!(
            fit_groups(&widths(), 10.0, 8.0, 40.0),
            GroupFit {
                visible: 0,
                overflow: 4
            }
        );
    }
}
