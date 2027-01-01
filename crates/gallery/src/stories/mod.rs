// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::dock::PanelControl;
use isonomic_ui::{AnyView, App, AppContext as _, Entity, Hsla, Pixels, Render, Window, px};

mod accordion_story;
mod alert_dialog_story;
mod alert_story;
mod app_bar_story;
mod aspect_ratio_story;
mod attachment_story;
mod audio_player_story;
mod avatar_story;
mod badge_story;
mod breadcrumb_story;
mod bubble_story;
mod button_story;
mod calendar_story;
mod call_to_action_story;
mod card_grid_story;
mod carousel_story;
mod chart_story;
mod checkbox_story;
mod collapsible_story;
mod color_picker_story;
mod color_swatches_story;
mod combobox_story;
mod command_story;
mod content_panel_story;
mod copy_button_story;
mod data_table_story;
mod date_field_story;
mod date_picker_story;
mod description_list_story;
mod dialog_story;
mod diff_story;
mod dock_story;
mod drawer_story;
mod dropdown_button_story;
mod editor_story;
mod empty_story;
mod form_story;
mod formatted_value_story;
mod grid_layout_story;
mod group_box_story;
mod hover_card_story;
mod icon_story;
mod image_compare_story;
mod image_grid_story;
mod image_story;
mod image_viewer_story;
mod image_wall_story;
mod inline_edit_story;
mod input_completion;
mod input_group_story;
mod input_story;
mod input_suggestions;
mod input_tokens;
mod key_hint_story;
mod label_story;
mod layout_direction_story;
mod list_story;
mod loading_overlay_story;
mod markdown_story;
mod marker_story;
mod menu_story;
mod message_scroller_story;
mod message_story;
mod meter_story;
mod native_menu_story;
mod notification_story;
mod number_input_story;
mod otp_input_story;
mod overlay_caption_story;
mod overlay_story;
mod page_heading_story;
mod pagination_story;
mod pointer_input_story;
mod pointing_popover_story;
mod popover_story;
mod progress_story;
mod qr_code_story;
mod questionnaire_story;
mod radio_story;
mod rating_story;
mod resizable_story;
mod rolling_number_story;
mod sample_pictures;
mod scale_bar_story;
mod scrollbar_story;
mod select_story;
mod separator_story;
mod settings_story;
mod shimmer_story;
mod sidebar_story;
mod skeleton_story;
mod slider_story;
mod speech_story;
mod spinner_story;
mod status_bar_story;
mod stepper_story;
mod switch_story;
mod table_story;
mod tabs_story;
mod tag_story;
mod textarea_story;
mod theme_story;
mod time_field_story;
mod time_picker_story;
mod timeline_story;
mod title_bar_story;
mod toggle_story;
mod toolbar_story;
mod tooltip_story;
mod tour_story;
mod tree_story;
mod typography_story;
mod video_player_story;
mod virtual_list_story;
mod wallet_story;
mod welcome_story;

// One page per duplicate set of the duplicates list, its members side by side.
pub(crate) mod duplicates;
// The stories of `isonomic-ui-extra`, which `build.rs` finds and registers.
pub(crate) mod extra;
// Whole screens composed from existing components, which `build.rs` finds
// and registers the same way.
pub(crate) mod screens;

pub use accordion_story::AccordionStory;
pub use alert_dialog_story::AlertDialogStory;
pub use alert_story::AlertStory;
pub use app_bar_story::AppBarStory;
pub use aspect_ratio_story::AspectRatioStory;
pub use attachment_story::AttachmentStory;
pub use audio_player_story::AudioPlayerStory;
pub use avatar_story::AvatarStory;
pub use badge_story::BadgeStory;
pub use breadcrumb_story::BreadcrumbStory;
pub use bubble_story::BubbleStory;
pub use button_story::ButtonStory;
pub use calendar_story::CalendarStory;
pub use call_to_action_story::CallToActionStory;
pub use card_grid_story::CardGridStory;
pub use carousel_story::CarouselStory;
pub use chart_story::ChartStory;
pub use checkbox_story::CheckboxStory;
pub use collapsible_story::CollapsibleStory;
pub use color_picker_story::ColorPickerStory;
pub use color_swatches_story::ColorSwatchesStory;
pub use combobox_story::ComboboxStory;
pub use command_story::CommandStory;
pub use content_panel_story::ContentPanelStory;
pub use copy_button_story::CopyButtonStory;
pub use data_table_story::DataTableStory;
pub use date_field_story::DateFieldStory;
pub use date_picker_story::DatePickerStory;
pub use description_list_story::DescriptionListStory;
pub use dialog_story::DialogStory;
pub use diff_story::DiffStory;
pub use dock_story::DockStory;
pub use drawer_story::DrawerStory;
pub use dropdown_button_story::DropdownButtonStory;
pub use editor_story::EditorStory;
pub use empty_story::EmptyStory;
pub use form_story::FormStory;
pub use formatted_value_story::FormattedValueStory;
pub use grid_layout_story::GridLayoutStory;
pub use group_box_story::GroupBoxStory;
pub use hover_card_story::HoverCardStory;
pub use icon_story::IconStory;
pub use image_compare_story::ImageCompareStory;
pub use image_grid_story::ImageGridStory;
pub use image_story::ImageStory;
pub use image_viewer_story::ImageViewerStory;
pub use image_wall_story::ImageWallStory;
pub use inline_edit_story::InlineEditStory;
pub use input_group_story::InputGroupStory;
pub use input_story::InputStory;
pub use key_hint_story::KeyHintStory;
pub use label_story::LabelStory;
pub use layout_direction_story::LayoutDirectionStory;
pub use list_story::ListStory;
pub use loading_overlay_story::LoadingOverlayStory;
pub use markdown_story::MarkdownStory;
pub use marker_story::MarkerStory;
pub use menu_story::MenuStory;
pub use message_scroller_story::MessageScrollerStory;
pub use message_story::MessageStory;
pub use meter_story::MeterStory;
pub use native_menu_story::NativeMenuStory;
pub use notification_story::NotificationStory;
pub use number_input_story::NumberInputStory;
pub use otp_input_story::OtpInputStory;
pub use overlay_caption_story::OverlayCaptionStory;
pub use overlay_story::OverlayStory;
pub use page_heading_story::PageHeadingStory;
pub use pagination_story::PaginationStory;
pub use pointer_input_story::PointerInputStory;
pub use pointing_popover_story::PointingPopoverStory;
pub use popover_story::PopoverStory;
pub use progress_story::ProgressStory;
pub use qr_code_story::QrCodeStory;
pub use questionnaire_story::QuestionnaireStory;
pub use radio_story::RadioStory;
pub use rating_story::RatingStory;
pub use resizable_story::ResizableStory;
pub use rolling_number_story::RollingNumberStory;
pub use scale_bar_story::ScaleBarStory;
pub use scrollbar_story::ScrollbarStory;
pub use select_story::SelectStory;
pub use separator_story::SeparatorStory;
pub use settings_story::SettingsStory;
pub use shimmer_story::ShimmerStory;
pub use sidebar_story::SidebarStory;
pub use skeleton_story::SkeletonStory;
pub use slider_story::SliderStory;
pub use speech_story::SpeechStory;
pub use spinner_story::SpinnerStory;
pub use status_bar_story::StatusBarStory;
pub use stepper_story::StepperStory;
pub use switch_story::SwitchStory;
pub use table_story::TableStory;
pub use tabs_story::TabsStory;
pub use tag_story::TagStory;
pub use textarea_story::TextareaStory;
pub use theme_story::ThemeColorsStory;
pub use time_field_story::TimeFieldStory;
pub use time_picker_story::TimePickerStory;
pub use timeline_story::TimelineStory;
pub use title_bar_story::TitleBarStory;
pub use toggle_story::ToggleStory;
pub use toolbar_story::ToolbarStory;
pub use tooltip_story::TooltipStory;
pub use tour_story::TourStory;
pub use tree_story::TreeStory;
pub use typography_story::TypographyStory;
pub use video_player_story::VideoPlayerStory;
pub use virtual_list_story::VirtualListStory;
pub use wallet_story::WalletStory;

pub use welcome_story::WelcomeStory;

pub(crate) fn init(cx: &mut App) {
    input_story::init(cx);
    combobox_story::init(cx);
    rating_story::init(cx);
    number_input_story::init(cx);
    textarea_story::init(cx);
    select_story::init(cx);
    popover_story::init(cx);
    menu_story::init(cx);
    tooltip_story::init(cx);
    otp_input_story::init(cx);
    tree_story::init(cx);
}

pub trait Story: Render + Sized {
    fn klass() -> &'static str {
        std::any::type_name::<Self>().split("::").last().unwrap()
    }

    fn title() -> &'static str;

    fn description() -> &'static str {
        ""
    }

    fn closable() -> bool {
        true
    }

    fn zoomable() -> Option<PanelControl> {
        Some(PanelControl::default())
    }

    fn title_bg() -> Option<Hsla> {
        None
    }

    fn paddings() -> Pixels {
        px(16.)
    }

    /// Optional logical end padding when the panel shows the demo alone.
    /// By default every edge uses [`Self::paddings`]. A demo above its
    /// documentation keeps that same inset on both sides.
    fn standalone_end_padding() -> Option<Pixels> {
        None
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render>;

    /// A small demo for the story's card in the library, drawn in place of
    /// the start of the full demo. `None` shows the full demo.
    fn card_preview() -> Option<fn(&mut Window, &mut App) -> isonomic_ui::AnyElement> {
        None
    }

    fn on_active(&mut self, active: bool, window: &mut Window, cx: &mut App) {
        let _ = active;
        let _ = window;
        let _ = cx;
    }

    fn on_active_any(view: AnyView, active: bool, window: &mut Window, cx: &mut App)
    where
        Self: 'static,
    {
        if let Some(story) = view.downcast::<Self>().ok() {
            cx.update_entity(&story, |story, cx| {
                story.on_active(active, window, cx);
            });
        }
    }
}

/// Runs `body` in a test application on a thread with the room an
/// application's main thread has: whole stories draw deeper than a test
/// thread's stack allows in a debug build.
#[cfg(test)]
fn in_app(body: fn(&mut isonomic_ui::TestAppContext)) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut cx = isonomic_ui::TestAppContext::single();
            // `crate::init` without the translations, which a process can
            // extend only once and another test already does.
            cx.update(|cx| {
                isonomic_ui::init(cx);
                crate::AppState::init(cx);
                crate::themes::init(cx);
                crate::stories::init(cx);
            });
            body(&mut cx);
            cx.quit();
        })
        .expect("the test thread starts")
        .join()
        .expect("the test passes");
}
