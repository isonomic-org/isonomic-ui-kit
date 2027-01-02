// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The category of every gallery panel. The twenty component categories are
//! the [`Category`] enum below, and [`PANEL_CATEGORIES`] is the one table that
//! places each panel. One more entry, [`Category::DuplicateSets`], lists the
//! pages that each show one set of similar components side by side.

use isonomic_ui::assets::IconName;

/// A category of the component catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Category {
    /// Buttons and actions.
    ButtonsActions,
    /// Text entry.
    TextEntry,
    /// Choice controls.
    ChoiceControls,
    /// Date and time.
    DateTime,
    /// Forms and settings.
    FormsSettings,
    /// Menus, overlays and notices.
    MenusOverlaysNotices,
    /// Navigation.
    Navigation,
    /// Layout and containers.
    LayoutContainers,
    /// Data display.
    DataDisplay,
    /// Progress and loading.
    ProgressLoading,
    /// Motion and decoration.
    MotionDecoration,
    /// Charts and metrics.
    ChartsMetrics,
    /// Conversation.
    Conversation,
    /// Approval and review.
    ApprovalReview,
    /// Run status.
    RunStatus,
    /// Agent maps and flow diagrams.
    AgentMapsFlowDiagrams,
    /// Timelines and schedules.
    TimelinesSchedules,
    /// Usage, cost and code maps.
    UsageCostCodeMaps,
    /// Boards and queues.
    BoardsQueues,
    /// Onboarding, integrations and billing.
    OnboardingIntegrationsBilling,
    /// Not a catalog category: the pages that show the members of one
    /// duplicate set side by side. Their table is `stories::duplicates`.
    DuplicateSets,
}

// The order and the names are the catalog's; the sidebar groups its stories
// by them.
impl Category {
    /// Every catalog category, in catalog order.
    pub(crate) const ALL: [Category; 20] = [
        Category::ButtonsActions,
        Category::TextEntry,
        Category::ChoiceControls,
        Category::DateTime,
        Category::FormsSettings,
        Category::MenusOverlaysNotices,
        Category::Navigation,
        Category::LayoutContainers,
        Category::DataDisplay,
        Category::ProgressLoading,
        Category::MotionDecoration,
        Category::ChartsMetrics,
        Category::Conversation,
        Category::ApprovalReview,
        Category::RunStatus,
        Category::AgentMapsFlowDiagrams,
        Category::TimelinesSchedules,
        Category::UsageCostCodeMaps,
        Category::BoardsQueues,
        Category::OnboardingIntegrationsBilling,
    ];

    /// The category's name as the catalog writes it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Category::ButtonsActions => "Buttons and actions",
            Category::TextEntry => "Text entry",
            Category::ChoiceControls => "Choice controls",
            Category::DateTime => "Date and time",
            Category::FormsSettings => "Forms and settings",
            Category::MenusOverlaysNotices => "Menus, overlays and notices",
            Category::Navigation => "Navigation",
            Category::LayoutContainers => "Layout and containers",
            Category::DataDisplay => "Data display",
            Category::ProgressLoading => "Progress and loading",
            Category::MotionDecoration => "Motion and decoration",
            Category::ChartsMetrics => "Charts and metrics",
            Category::Conversation => "Conversation",
            Category::ApprovalReview => "Approval and review",
            Category::RunStatus => "Run status",
            Category::AgentMapsFlowDiagrams => "Agent maps and flow diagrams",
            Category::TimelinesSchedules => "Timelines and schedules",
            Category::UsageCostCodeMaps => "Usage, cost and code maps",
            Category::BoardsQueues => "Boards and queues",
            Category::OnboardingIntegrationsBilling => "Onboarding, integrations and billing",
            Category::DuplicateSets => "Duplicate sets",
        }
    }

    /// The icon that leads the category's label in the sidebar.
    pub(crate) fn icon(self) -> IconName {
        match self {
            Category::ButtonsActions => IconName::Touch1,
            Category::TextEntry => IconName::TextCreation,
            Category::ChoiceControls => IconName::RadioButtonChecked,
            Category::DateTime => IconName::Calendar,
            Category::FormsSettings => IconName::SettingsAdjust,
            Category::MenusOverlaysNotices => IconName::Notification,
            Category::Navigation => IconName::Compass,
            Category::LayoutContainers => IconName::Layers,
            Category::DataDisplay => IconName::DataTable,
            Category::ProgressLoading => IconName::InProgress,
            Category::MotionDecoration => IconName::MagicWand,
            Category::ChartsMetrics => IconName::ChartLine,
            Category::Conversation => IconName::Chat,
            Category::ApprovalReview => IconName::TaskApproved,
            Category::RunStatus => IconName::Activity,
            Category::AgentMapsFlowDiagrams => IconName::Flow,
            Category::TimelinesSchedules => IconName::Time,
            Category::UsageCostCodeMaps => IconName::Meter,
            Category::BoardsQueues => IconName::Column,
            Category::OnboardingIntegrationsBilling => IconName::Rocket,
            Category::DuplicateSets => IconName::Copy,
        }
    }

    /// The category of the panel whose story type is `klass`
    /// (`OtpInputStory` is the panel `otp_input`).
    pub(crate) fn of_story(klass: &str) -> Option<Category> {
        if crate::stories::duplicates::is_page(klass) {
            return Some(Category::DuplicateSets);
        }
        let key = panel_key(klass);
        PANEL_CATEGORIES
            .iter()
            .find(|(_, panels)| panels.contains(&key.as_str()))
            .map(|(category, _)| *category)
    }
}

/// The table key of a story type: its name without `Story`, in snake case,
/// which is also the story's file name for the extra components and screens.
pub(crate) fn panel_key(klass: &str) -> String {
    let name = klass.strip_suffix("Story").unwrap_or(klass);
    let mut key = String::with_capacity(name.len() + 4);
    for ch in name.chars() {
        if ch.is_ascii_uppercase() && !key.is_empty() {
            key.push('_');
        }
        key.push(ch.to_ascii_lowercase());
    }
    key
}

/// Every gallery panel under its catalog category. In each row the kit
/// panels come first, then the extra components in catalog order, then the
/// screens. A panel that shows no single catalog component sits with the
/// nearest one: the introduction, typography and theme colours with data
/// display, a screen with the category of what it is mostly made of.
pub(crate) const PANEL_CATEGORIES: &[(Category, &[&str])] = &[
    (
        Category::ButtonsActions,
        &[
            "button",
            "call_to_action",
            "dropdown_button",
            "toggle",
            "copy_button",
            "action_button",
            "labelled_icon_button",
            "toggle_button_set",
            "reaction_bar",
            "described_dropdown",
        ],
    ),
    (
        Category::TextEntry,
        &[
            "input",
            "textarea",
            "editor",
            "number_input",
            "otp_input",
            "input_group",
            "inline_edit",
            "amount_stepper",
            "autosave_notes",
            "checked_text_field",
            "tag_input",
            "verification_code_field",
            "quick_edit_popover",
        ],
    ),
    (
        Category::ChoiceControls,
        &[
            "checkbox",
            "radio",
            "switch",
            "slider",
            "rating",
            "select",
            "combobox",
            "color_picker",
            "color_swatches",
            "pointer_input",
            "questionnaire",
            "select_all_checklist",
            "score_rating",
            "form_select",
            "search_picker",
            "contrast_color_picker",
            "segmented_switcher",
            "filter_menu",
            "model_picker",
            "model_row",
            "autonomy_level_control",
        ],
    ),
    (
        Category::DateTime,
        &[
            "calendar",
            "date_field",
            "date_picker",
            "time_field",
            "time_picker",
            "due_date_picker",
            "period_picker",
            "time_slot_picker",
        ],
    ),
    (
        Category::FormsSettings,
        &[
            "form",
            "settings",
            "labelled_field",
            "setting_toggle_row",
            "form_card",
            "step_form_wizard",
            "integration_settings_card",
            "billing_phase_editor",
        ],
    ),
    (
        Category::MenusOverlaysNotices,
        &[
            "menu",
            "native_menu",
            "command",
            "popover",
            "pointing_popover",
            "hover_card",
            "overlay",
            "tooltip",
            "dialog",
            "alert_dialog",
            "drawer",
            "notification",
            "alert",
            "tour",
            "loading_overlay",
            "command_palette",
            "row_actions_menu",
            "explained_tooltip",
            "entity_preview_card",
            "typed_confirm_dialog",
            "toast_queue",
            "notice_stack",
            "profile_menu",
        ],
    ),
    (
        Category::Navigation,
        &[
            "tabs",
            "breadcrumb",
            "pagination",
            "sidebar",
            "stepper",
            "tree",
            "app_bar",
            "page_heading",
            "toolbar",
            "status_bar",
            "title_bar",
            "content_panel",
            "path_breadcrumb",
            "page_navigator",
            "folder_tree",
            "conversation_list",
        ],
    ),
    (
        Category::LayoutContainers,
        &[
            "accordion",
            "collapsible",
            "group_box",
            "separator",
            "resizable",
            "dock",
            "grid_layout",
            "card_grid",
            "aspect_ratio",
            "scrollbar",
            "virtual_list",
            "carousel",
            "layout_direction",
            "card",
            "split_view",
            "fading_scroll_area",
            "labelled_divider",
            "result_carousel",
        ],
    ),
    (
        Category::DataDisplay,
        &[
            "welcome",
            "list",
            "table",
            "data_table",
            "description_list",
            "timeline",
            "badge",
            "tag",
            "label",
            "key_hint",
            "icon",
            "avatar",
            "marker",
            "formatted_value",
            "rolling_number",
            "image_grid",
            "image_viewer",
            "audio_player",
            "video_player",
            "image_compare",
            "overlay_caption",
            "scale_bar",
            "qr_code",
            "image_wall",
            "image",
            "empty",
            "markdown",
            "typography",
            "theme_colors",
            "diff",
            "sortable_table",
            "data_tree_viewer",
            "media_list_row",
            "artifact_tile",
            "status_badge",
            "shortcut_keys",
            "identity_avatar",
            "empty_state_panel",
            "wordmark",
            "isonomic_mark",
            "code_block",
            "terminal_output",
        ],
    ),
    (
        Category::ProgressLoading,
        &[
            "progress",
            "meter",
            "spinner",
            "skeleton",
            "shimmer",
            "progress_ring",
            "loading_placeholder",
            "phase_loader",
            "thinking_indicator",
            "orb",
            "background_tasks_pill",
            "tick_gauge",
        ],
    ),
    (
        Category::MotionDecoration,
        &[
            "crossfade",
            "gradient_floor",
            "gradient_text",
            "grid_background",
            "text_reveal",
            "tilt_card",
        ],
    ),
    (
        Category::ChartsMetrics,
        &[
            "chart",
            "chart_card",
            "stacked_breakdown_chart",
            "diverging_bars",
            "dot_histogram",
            "hexagon_density_map",
            "isometric_stacked_bars",
            "mirrored_dot_strips",
            "radial_dot_cycle",
            "fit_field",
            "reach_rings",
            "hourly_delivery_heatmap",
            "sender_triage_scatter",
            "stat_grid",
            "metric_trend_card",
            "metric_change_list",
            "total_breakdown_card",
            "renewal_clock",
            "stage_stopwatch",
            "latency_range",
            "negotiation_range_card",
            "data_answer_screen",
        ],
    ),
    (
        Category::Conversation,
        &[
            "message",
            "bubble",
            "message_scroller",
            "attachment",
            "speech",
            "chat_thread",
            "sent_message",
            "prompt_composer",
            "run_control_composer",
            "prompt_suggestions",
            "prompt_template_library",
            "message_action_bar",
            "streamed_answer",
            "sourced_answer",
            "source_list",
            "comment_thread",
            "comments_panel",
            "agent_message_stream",
            "voice_session",
            "voice_call_monitor",
            "writing_assistant_card",
            "file_dropzone",
            "artifact_panel",
            "live_cursors_overlay",
            "catch_up_summary",
            "chat_screen",
            "booking_assistant_screen",
            "support_widget_screen",
        ],
    ),
    (
        Category::ApprovalReview,
        &[
            "approval_card",
            "approval_stack",
            "confirmation_card",
            "permission_prompt",
            "wallet",
            "question_card",
            "quick_decision_list",
            "draft_review_card",
            "text_review_card",
            "review_queue_workspace",
            "recommendation_card",
            "plan_editor",
            "file_change_review",
            "inline_diff_review",
            "change_ledger",
            "memory_manager_panel",
            "variant_comparison_card",
        ],
    ),
    (
        Category::RunStatus,
        &[
            "run_status_bar",
            "run_monitor_card",
            "run_panel",
            "run_steering_panel",
            "reasoning_steps_panel",
            "reasoning_summary",
            "step_trail",
            "tool_call_card",
            "deep_research_progress",
            "findings_feed",
            "checkpoint_timeline",
            "activity_recap",
            "coding_agent_screen",
        ],
    ),
    (
        Category::AgentMapsFlowDiagrams,
        &[
            "agent_finder",
            "agent_fleet",
            "agent_hierarchy_cards",
            "agent_org_chart",
            "agent_network_graph",
            "agent_metro_map",
            "agent_loop",
            "agent_router",
            "agent_state_machine",
            "agent_workbench",
            "agent_run_tree",
            "agent_issue_stack",
            "multi_agent_dashboard",
            "petri_net",
            "flow_builder",
            "decision_table",
            "fault_tree",
            "option_tree",
            "handoff_relay",
            "relay_run",
            "handoff_swimlanes",
            "sequence_diagram",
            "model_router",
            "fallback_route_view",
            "tool_fanout_graph",
            "tool_reach_map",
            "guardrail_funnel",
            "elimination_bracket",
            "agent_console_screen",
        ],
    ),
    (
        Category::TimelinesSchedules,
        &[
            "trace_timeline",
            "critical_path",
            "agent_timeline_lanes",
            "agent_timing",
            "agent_time_split",
            "planned_vs_actual_timeline",
            "edit_timeline",
            "event_log_brush",
            "commit_trail",
            "version_score_timeline",
            "run_window",
            "run_schedule_board",
            "rate_limit_scheduler",
        ],
    ),
    (
        Category::UsageCostCodeMaps,
        &[
            "usage_meter",
            "context_treemap",
            "context_usage_grid",
            "cost_breakdown_waterfall",
            "token_flow",
            "tool_activity",
            "repo_map",
            "merge_conflict_matrix",
        ],
    ),
    (
        Category::BoardsQueues,
        &[
            "task_board",
            "assignment_board",
            "task_inbox_board",
            "job_queue_view",
            "task_cell_grid",
            "evaluation_case_grid",
            "evaluation_track",
            "attempt_comparison_list",
            "project_summary_card",
            "handoff_inbox_screen",
        ],
    ),
    (
        Category::OnboardingIntegrationsBilling,
        &[
            "onboarding_checklist",
            "onboarding_frame",
            "grouped_setup_checklist",
            "tips_grid",
            "app_directory",
            "catalog_card",
            "integration_picker",
            "tool_server_list",
            "pricing_plans",
            "invoice_credit",
            "client_context",
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::{Category, PANEL_CATEGORIES, panel_key};
    use std::collections::HashSet;

    /// The story types of the kit panels, read from the list in `gallery.rs`.
    fn kit_panels() -> Vec<String> {
        include_str!("gallery.rs")
            .split("StoryContainer::panel::<")
            .skip(1)
            .filter_map(|rest| rest.split('>').next())
            .map(panel_key)
            .collect()
    }

    /// The stories `build.rs` registers from `src/stories/<group>/`.
    fn file_panels(group: &str) -> Vec<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/stories")
            .join(group);
        std::fs::read_dir(dir)
            .expect("the story directory exists")
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let name = path.file_stem()?.to_str()?.to_owned();
                (path.extension()? == "rs" && name != "mod").then_some(name)
            })
            .collect()
    }

    #[test]
    fn story_types_map_to_table_keys() {
        assert_eq!(panel_key("OtpInputStory"), "otp_input");
        assert_eq!(panel_key("CardStory"), "card");
        assert_eq!(
            Category::of_story("ButtonStory"),
            Some(Category::ButtonsActions)
        );
        assert_eq!(
            Category::of_story("AgentOrgChartStory"),
            Some(Category::AgentMapsFlowDiagrams)
        );
        assert_eq!(Category::of_story("MissingStory"), None);
        assert_eq!(
            Category::of_story("DuplicatesK1Story"),
            Some(Category::DuplicateSets)
        );
    }

    #[test]
    fn every_panel_has_exactly_one_category() {
        let mut seen = HashSet::new();
        for (category, panels) in PANEL_CATEGORIES {
            for panel in *panels {
                assert!(
                    seen.insert(*panel),
                    "{panel} is listed twice ({category:?})"
                );
            }
        }

        let mut panels = kit_panels();
        assert!(panels.len() > 90, "the kit panel list was read");
        panels.extend(file_panels("extra"));
        panels.extend(file_panels("screens"));
        let missing: Vec<_> = panels
            .iter()
            .filter(|panel| !seen.contains(panel.as_str()))
            .collect();
        assert!(missing.is_empty(), "panels with no category: {missing:?}");

        let known: HashSet<_> = panels.iter().map(String::as_str).collect();
        let stale: Vec<_> = seen.iter().filter(|key| !known.contains(*key)).collect();
        assert!(stale.is_empty(), "table rows with no panel: {stale:?}");
    }

    #[test]
    fn the_sections_list_every_category_once() {
        let listed: HashSet<_> = PANEL_CATEGORIES.iter().map(|(c, _)| *c).collect();
        assert_eq!(listed.len(), PANEL_CATEGORIES.len());
        assert_eq!(listed.len(), Category::ALL.len());
        let mut labels: HashSet<_> = Category::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels.len(), Category::ALL.len());
        assert!(!Category::ALL.contains(&Category::DuplicateSets));
        assert!(labels.insert(Category::DuplicateSets.label()));
    }
}
