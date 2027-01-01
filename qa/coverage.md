# Component test coverage

Written by `qa/report/coverage.py`; do not edit by hand. Every story runs C1 to C12 on every
machine of the Component QA workflow (`.github/workflows/component-qa.yml`): the cloud Mac
runners, Linux and Windows. C12 is the interaction check: hover, pressed, cursor, focus,
disabled and keyboard for every interactive part, data grid rows, cells and headers included.

- Components and pieces: 393 (14 modules exempt: they draw nothing)
- Covered by a story, so by C1 to C12: **393 of 393 (100%)**
- With their own script (C4, C5): 66

Tests: C1–C12 run on the story in every Component QA run; S, its own script.
The run's own copy of this report, with each check's and each C12
facet's verdict on every machine, is `coverage.md` in the run's summary.

## crates/component

| Component | Story | Tests |
|---|---|---|
| accordion | base-accordion | C1–C12 |
| alert | base-alert | C1–C12 |
| app_bar | base-appbar | C1–C12 |
| aspect_ratio | base-aspect-ratio | C1–C12 |
| attachment | base-attachment | C1–C12 |
| audio_player | base-audio-player | C1–C12 |
| avatar | base-avatar | C1–C12 |
| avatar/avatar (image, initials and fallback) | base-avatar | C1–C12 |
| avatar/avatar_group (stacked avatars and the overflow count) | base-avatar | C1–C12 |
| badge | base-badge | C1–C12 |
| breadcrumb | base-breadcrumb | C1–C12 |
| bubble | base-bubble | C1–C12 |
| button | base-button | C1–C12 |
| button/button (every variant, sizes, disabled and loading) | base-button | C1–C12 |
| button/button_group (grouped buttons, single and multiple choice) | base-button | C1–C12 |
| button/button_icon (icon-only buttons) | base-button | C1–C12 |
| button/dropdown_button (the button with its menu) | base-dropdownbutton | C1–C12 |
| button/toggle (on and off states) | base-toggle | C1–C12 |
| card_grid | base-card-grid | C1–C12 |
| carousel | base-carousel | C1–C12 |
| carousel/carousel (slides, previous and next, dots) | base-carousel | C1–C12 |
| carousel/scroll_mask (the faded edges) | base-carousel | C1–C12 |
| chart | base-chart | C1–C12 |
| chart/area_chart (area chart) | base-chart | C1–C12 |
| chart/bar_chart (bar chart) | base-chart | C1–C12 |
| chart/candlestick_chart (candlestick chart) | base-chart | C1–C12 |
| chart/line_chart (line chart) | base-chart | C1–C12 |
| chart/pie_chart (pie chart) | base-chart | C1–C12 |
| chart/radar_chart (radar chart) | base-chart | C1–C12 |
| chart/sankey_chart (sankey chart) | base-chart | C1–C12 |
| checkbox | base-checkbox | C1–C12 |
| collapsible | base-collapsible | C1–C12 |
| color_picker | base-colorpicker | C1–C12 |
| color_swatches | base-color-swatches | C1–C12 |
| combobox | base-combobox | C1–C12 |
| command | base-command | C1–C12 |
| command/command (the palette, filtering) | base-command | C1–C12 |
| command/item (rows, highlight, Enter) | base-command | C1–C12 |
| content_panel | base-content-panel | C1–C12 |
| copy_button | base-copybutton | C1–C12 |
| description_list | base-descriptionlist | C1–C12 |
| dialog | base-dialog | C1–C12 |
| dialog/dialog (open, close, Escape, focus trap) | base-dialog | C1–C12 |
| dialog/alert_dialog (confirm and cancel) | base-alertdialog | C1–C12 |
| dialog/header (header) | base-dialog | C1–C12 |
| dialog/title (title) | base-dialog | C1–C12 |
| dialog/description (description) | base-dialog | C1–C12 |
| dialog/footer (footer actions) | base-dialog | C1–C12 |
| dialog/content (body) | base-dialog | C1–C12 |
| diff | base-diff | C1–C12 |
| dock | base-dock | C1–C12 |
| dock/dock (dock areas) | base-dock | C1–C12 |
| dock/panel (panels) | base-dock | C1–C12 |
| dock/tab_panel (tabbed panels, tab drag) | base-dock | C1–C12 |
| drawer | base-drawer | C1–C12 |
| empty | base-empty | C1–C12 |
| form | base-form | C1–C12 |
| form/form (layout) | base-form | C1–C12 |
| form/field (label, help and error) | base-form | C1–C12 |
| formatted_value | base-formatted-values | C1–C12 |
| grid_layout | base-gridlayout | C1–C12 |
| group_box | base-groupbox | C1–C12 |
| highlighter | base-editor, code-block, tool-call-card | C1–C12 S |
| hover_card | base-hovercard | C1–C12 |
| icon | base-icon | C1–C12 |
| image_compare | base-image-compare | C1–C12 |
| image_grid | base-image-grid | C1–C12 |
| image_viewer | base-image-viewer | C1–C12 |
| image_wall | base-image-wall | C1–C12 |
| inline_edit | base-inline-edit | C1–C12 |
| input | base-input | C1–C12 |
| input/input (text field, caret, selection, disabled) | base-input | C1–C12 |
| input/textarea (multi-line field) | base-textarea | C1–C12 |
| input/number_input (steppers and arrows) | base-numberinput | C1–C12 |
| input/otp_input (one box per digit) | base-otpinput | C1–C12 |
| input/clear_button (the clear button) | base-input | C1–C12 |
| input/group (input groups with prefix and suffix) | base-input-group | C1–C12 |
| input/list_input (list editing) | base-input | C1–C12 |
| input/search (search field) | base-input | C1–C12 |
| input/token (tokens inside a field) | base-input, tag-input | C1–C12 S |
| input/editor (code editor) | base-editor | C1–C12 |
| key_hint | base-keyhint | C1–C12 |
| label | base-label | C1–C12 |
| link | base-bubble, base-button, base-empty … | C1–C12 |
| list | base-list | C1–C12 |
| list/list (scrolling, keyboard selection) | base-list | C1–C12 |
| list/list_item (rows, hover, selected) | base-list | C1–C12 |
| list/separator_item (separators) | base-list | C1–C12 |
| list/loading (loading rows) | base-list | C1–C12 |
| loading_overlay | base-loading-overlay | C1–C12 |
| marker | base-marker | C1–C12 |
| menu | base-menu | C1–C12 S |
| menu/popup_menu (popup menu, keyboard) | base-menu | C1–C12 S |
| menu/context_menu (right-click menu) | base-menu | C1–C12 S |
| menu/dropdown_menu (menu from a trigger) | base-menu | C1–C12 S |
| menu/app_menu_bar (the app's menu bar) | base-menu | C1–C12 S |
| menu/menu_item (items, check items, submenus, disabled items) | base-menu | C1–C12 S |
| message | base-message | C1–C12 |
| message_scroller | base-messagescroller | C1–C12 |
| meter | base-meter | C1–C12 |
| native_menu | base-nativemenu | C1–C12 |
| notification | base-notification | C1–C12 |
| overlay_caption | base-overlay-caption | C1–C12 |
| page_heading | base-page-heading | C1–C12 |
| pagination | base-pagination | C1–C12 |
| plot | base-chart | C1–C12 |
| pointing_popover | base-pointing-popover | C1–C12 |
| popover | base-popover | C1–C12 |
| progress | base-progress | C1–C12 |
| progress/progress (bar) | base-progress | C1–C12 |
| progress/progress_circle (ring) | base-progress | C1–C12 |
| progress/segmented_bar (segmented bar) | base-progress | C1–C12 |
| qr_code | base-qr-code | C1–C12 |
| questionnaire | base-questionnaire | C1–C12 |
| radio | base-radio | C1–C12 |
| rating | base-rating | C1–C12 |
| resizable | base-resizable | C1–C12 |
| rolling_number | base-rolling-number | C1–C12 |
| root | base-notification, base-dialog, base-drawer | C1–C12 |
| scale_bar | base-scale-bar | C1–C12 |
| scroll | base-chart, base-scrollbar, base-theme-colors … | C1–C12 |
| searchable_list | base-combobox, base-toolbar | C1–C12 |
| select | base-select | C1–C12 |
| separator | base-separator | C1–C12 |
| setting | base-settings | C1–C12 |
| setting/settings (the settings window) | base-settings | C1–C12 |
| setting/page (pages) | base-settings | C1–C12 |
| setting/group (groups) | base-settings | C1–C12 |
| setting/item (rows with their controls) | base-settings | C1–C12 |
| shimmer | base-shimmer | C1–C12 |
| sidebar | base-sidebar | C1–C12 S |
| sidebar/header (header) | base-sidebar | C1–C12 S |
| sidebar/footer (footer) | base-sidebar | C1–C12 S |
| sidebar/group (groups, collapse) | base-sidebar | C1–C12 S |
| sidebar/menu (menu rows, hover, selected, keyboard) | base-menu | C1–C12 S |
| skeleton | base-skeleton | C1–C12 |
| slider | base-slider | C1–C12 |
| speech | base-speech | C1–C12 |
| speech/button (the microphone button) | base-button | C1–C12 |
| speech/indicator (listening indicator) | base-speech | C1–C12 |
| speech/level (input level) | base-speech | C1–C12 |
| speech/waveform (waveform) | base-speech | C1–C12 |
| speech/surface (the speech surface) | base-speech | C1–C12 |
| spinner | base-spinner | C1–C12 |
| status_bar | base-statusbar | C1–C12 |
| stepper | base-stepper | C1–C12 |
| stepper/stepper (steps) | base-stepper | C1–C12 |
| stepper/item (step items) | base-stepper | C1–C12 |
| stepper/trigger (step triggers, keyboard) | base-stepper | C1–C12 |
| switch | base-switch | C1–C12 |
| tab | base-editor, base-layout-direction, base-tabs | C1–C12 |
| tab/tab (tabs, hover, selected) | base-editor, base-layout-direction, base-tabs | C1–C12 |
| tab/tab_bar (the bar, scrolling, keyboard) | base-editor, base-layout-direction, base-tabs | C1–C12 |
| tab/tab_panels (panels) | base-editor, base-layout-direction, base-tabs | C1–C12 |
| table | base-table, base-datatable | C1–C12 S |
| table/column (column header, sort button, resize band (column-resize cursor, drag), reorder drag) | base-datatable | C1–C12 S |
| table/data_table (the grid itself, scrolling, fixed columns, column groups) | base-datatable | C1–C12 S |
| table/delegate (body rows and cells as the delegate draws them, row context menu) | base-datatable | C1–C12 S |
| table/loading (loading rows at the end of the grid) | base-datatable | C1–C12 S |
| table/state (row, column and cell selection, Up and Down, keyboard focus) | base-datatable | C1–C12 S |
| table/table (the static table (head, body and footer cells)) | base-table | C1–C12 S |
| tag | base-tag | C1–C12 |
| text | base-introduction, base-alert, base-checkbox … | C1–C12 |
| theme | base-theme-colors | C1–C12 |
| time | base-calendar, base-datefield, base-datepicker … | C1–C12 |
| time/calendar (days, months, keyboard) | base-calendar | C1–C12 |
| time/date_field (segments, arrows) | base-datefield | C1–C12 |
| time/date_picker (the picker popover) | base-datepicker | C1–C12 |
| time/time_field (segments, arrows) | base-timefield | C1–C12 |
| time/time_picker (the picker popover) | base-timepicker | C1–C12 |
| timeline | base-timeline | C1–C12 |
| title_bar | base-titlebar | C1–C12 |
| toolbar | base-toolbar | C1–C12 |
| tooltip | base-tooltip | C1–C12 |
| touch_selection | base-input, base-textarea | C1–C12 |
| touch_selection/handle (selection handles) | base-input, base-textarea | C1–C12 |
| touch_selection/edit_menu (the edit menu above a selection) | base-input, base-textarea | C1–C12 |
| tour | base-product-tour | C1–C12 |
| tree | base-tree | C1–C12 |
| typeahead | base-select | C1–C12 |
| video_player | base-video-player | C1–C12 |
| virtual_list | base-virtuallist | C1–C12 |
| wallet | base-wallet | C1–C12 |
| window_border | base-introduction | C1–C12 |

## crates/extra

Each component's story has its name, with `-` for `_`.

| Component | Tests |
|---|---|
| action_button | C1–C12 |
| activity_recap | C1–C12 |
| agent_finder | C1–C12 |
| agent_fleet | C1–C12 |
| agent_hierarchy_cards | C1–C12 |
| agent_issue_stack | C1–C12 |
| agent_loop | C1–C12 |
| agent_message_stream | C1–C12 |
| agent_metro_map | C1–C12 |
| agent_network_graph | C1–C12 |
| agent_org_chart | C1–C12 |
| agent_router | C1–C12 |
| agent_run_tree | C1–C12 |
| agent_state_machine | C1–C12 |
| agent_time_split | C1–C12 |
| agent_timeline_lanes | C1–C12 |
| agent_timing | C1–C12 |
| agent_workbench | C1–C12 |
| amount_stepper | C1–C12 |
| app_directory | C1–C12 |
| approval_card | C1–C12 S |
| approval_stack | C1–C12 |
| artifact_panel | C1–C12 |
| artifact_tile | C1–C12 |
| assignment_board | C1–C12 |
| attempt_comparison_list | C1–C12 S |
| autonomy_level_control | C1–C12 S |
| autosave_notes | C1–C12 |
| background_tasks_pill | C1–C12 |
| billing_phase_editor | C1–C12 |
| card | C1–C12 S |
| catalog_card | C1–C12 |
| catch_up_summary | C1–C12 |
| change_ledger | C1–C12 |
| chart_card | C1–C12 |
| chat_thread | C1–C12 |
| checked_text_field | C1–C12 |
| checkpoint_timeline | C1–C12 |
| client_context | C1–C12 |
| code_block | C1–C12 S |
| command_palette | C1–C12 S |
| comment_thread | C1–C12 S |
| comments_panel | C1–C12 |
| commit_trail | C1–C12 |
| confirmation_card | C1–C12 |
| context_treemap | C1–C12 |
| context_usage_grid | C1–C12 S |
| contrast_color_picker | C1–C12 |
| conversation_list | C1–C12 |
| cost_breakdown_waterfall | C1–C12 |
| critical_path | C1–C12 |
| crossfade | C1–C12 |
| data_tree_viewer | C1–C12 |
| decision_table | C1–C12 |
| deep_research_progress | C1–C12 |
| described_dropdown | C1–C12 |
| diverging_bars | C1–C12 |
| dot_histogram | C1–C12 |
| draft_review_card | C1–C12 S |
| due_date_picker | C1–C12 |
| edit_timeline | C1–C12 |
| elimination_bracket | C1–C12 S |
| empty_state_panel | C1–C12 |
| entity_preview_card | C1–C12 |
| evaluation_case_grid | C1–C12 |
| evaluation_track | C1–C12 |
| event_log_brush | C1–C12 |
| explained_tooltip | C1–C12 |
| fading_scroll_area | C1–C12 |
| fallback_route_view | C1–C12 S |
| fault_tree | C1–C12 |
| file_change_review | C1–C12 |
| file_dropzone | C1–C12 S |
| filter_menu | C1–C12 S |
| findings_feed | C1–C12 |
| fit_field | C1–C12 |
| flow_builder | C1–C12 |
| folder_tree | C1–C12 |
| form_card | C1–C12 |
| form_select | C1–C12 |
| gradient_floor | C1–C12 |
| gradient_text | C1–C12 |
| grid_background | C1–C12 |
| grouped_setup_checklist | C1–C12 S |
| guardrail_funnel | C1–C12 |
| handoff_relay | C1–C12 |
| handoff_swimlanes | C1–C12 |
| hexagon_density_map | C1–C12 |
| hourly_delivery_heatmap | C1–C12 |
| identity_avatar | C1–C12 |
| inline_diff_review | C1–C12 |
| integration_picker | C1–C12 S |
| integration_settings_card | C1–C12 |
| invoice_credit | C1–C12 |
| isometric_stacked_bars | C1–C12 |
| isonomic_mark | C1–C12 |
| job_queue_view | C1–C12 |
| labelled_divider | C1–C12 |
| labelled_field | C1–C12 |
| labelled_icon_button | C1–C12 |
| latency_range | C1–C12 |
| live_cursors_overlay | C1–C12 |
| loading_placeholder | C1–C12 |
| media_list_row | C1–C12 |
| memory_manager_panel | C1–C12 |
| merge_conflict_matrix | C1–C12 |
| message_action_bar | C1–C12 S |
| metric_change_list | C1–C12 S |
| metric_trend_card | C1–C12 S |
| mirrored_dot_strips | C1–C12 |
| model_picker | C1–C12 S |
| model_router | C1–C12 |
| model_row | C1–C12 |
| multi_agent_dashboard | C1–C12 |
| negotiation_range_card | C1–C12 |
| notice_stack | C1–C12 S |
| onboarding_checklist | C1–C12 S |
| onboarding_frame | C1–C12 |
| option_tree | C1–C12 |
| orb | C1–C12 |
| page_navigator | C1–C12 |
| path_breadcrumb | C1–C12 |
| period_picker | C1–C12 |
| permission_prompt | C1–C12 S |
| petri_net | C1–C12 |
| phase_loader | C1–C12 S |
| plan_editor | C1–C12 S |
| planned_vs_actual_timeline | C1–C12 S |
| pricing_plans | C1–C12 |
| profile_menu | C1–C12 S |
| progress_ring | C1–C12 |
| project_summary_card | C1–C12 |
| prompt_composer | C1–C12 S |
| prompt_suggestions | C1–C12 |
| prompt_template_library | C1–C12 |
| question_card | C1–C12 S |
| quick_decision_list | C1–C12 S |
| quick_edit_popover | C1–C12 |
| radial_dot_cycle | C1–C12 |
| rate_limit_scheduler | C1–C12 |
| reach_rings | C1–C12 |
| reaction_bar | C1–C12 S |
| reasoning_steps_panel | C1–C12 S |
| reasoning_summary | C1–C12 |
| recommendation_card | C1–C12 S |
| relay_run | C1–C12 |
| renewal_clock | C1–C12 |
| repo_map | C1–C12 |
| result_carousel | C1–C12 |
| review_queue_workspace | C1–C12 |
| row_actions_menu | C1–C12 |
| run_control_composer | C1–C12 |
| run_monitor_card | C1–C12 |
| run_panel | C1–C12 |
| run_schedule_board | C1–C12 |
| run_status_bar | C1–C12 S |
| run_steering_panel | C1–C12 S |
| run_window | C1–C12 |
| score_rating | C1–C12 |
| search_picker | C1–C12 |
| segmented_switcher | C1–C12 |
| select_all_checklist | C1–C12 |
| sender_triage_scatter | C1–C12 |
| sent_message | C1–C12 |
| sequence_diagram | C1–C12 |
| setting_toggle_row | C1–C12 |
| shortcut_keys | C1–C12 |
| sortable_table | C1–C12 |
| source_list | C1–C12 |
| sourced_answer | C1–C12 S |
| split_view | C1–C12 |
| stacked_breakdown_chart | C1–C12 S |
| stage_stopwatch | C1–C12 |
| stat_grid | C1–C12 |
| status_badge | C1–C12 |
| step_form_wizard | C1–C12 |
| step_trail | C1–C12 |
| streamed_answer | C1–C12 S |
| tag_input | C1–C12 S |
| task_board | C1–C12 |
| task_cell_grid | C1–C12 S |
| task_inbox_board | C1–C12 |
| terminal_output | C1–C12 |
| text_reveal | C1–C12 |
| text_review_card | C1–C12 |
| thinking_indicator | C1–C12 S |
| tick_gauge | C1–C12 |
| tilt_card | C1–C12 |
| time_slot_picker | C1–C12 |
| tips_grid | C1–C12 S |
| toast_queue | C1–C12 |
| toggle_button_set | C1–C12 |
| token_flow | C1–C12 |
| tool_activity | C1–C12 |
| tool_call_card | C1–C12 S |
| tool_fanout_graph | C1–C12 |
| tool_reach_map | C1–C12 |
| tool_server_list | C1–C12 |
| total_breakdown_card | C1–C12 S |
| trace_timeline | C1–C12 |
| typed_confirm_dialog | C1–C12 S |
| usage_meter | C1–C12 S |
| variant_comparison_card | C1–C12 S |
| verification_code_field | C1–C12 |
| version_score_timeline | C1–C12 |
| voice_call_monitor | C1–C12 |
| voice_session | C1–C12 |
| wordmark | C1–C12 |
| writing_assistant_card | C1–C12 |

## Notes

- root: the overlay layers (dialogs, drawers, notifications) of every window
- title_bar: window controls show only where the window draws its own decorations
- touch_selection: shown after a long touch press; the driver sends no touch input yet, so only its absence is checked
- window_border: wraps every QA window; drawn as a passthrough under server decorations

## Exempt modules

| Module | Why |
|---|---|
| component_traits | traits that components implement; nothing to draw |
| element_ext | element helper methods; nothing to draw |
| global_state | app-wide state store; nothing to draw |
| history | undo and redo stack used by inputs; nothing to draw |
| index_path | row and section index type; nothing to draw |
| inspector | developer inspector hooks, off in release builds |
| look | surface, elevation and hover-fade tokens; checked through every component that uses them |
| now_playing | lets one player sound at a time; draws nothing itself |
| output_device | tells whether the sound's device is still there; draws nothing itself |
| picture | loads pictures for the parts that show large ones; draws nothing itself |
| press_tint | the hover and press wash; C12 checks it on every part that uses it |
| sizing | size tokens; nothing to draw |
| styled | style helper traits; nothing to draw |
| window_ext | window helper methods; nothing to draw |
