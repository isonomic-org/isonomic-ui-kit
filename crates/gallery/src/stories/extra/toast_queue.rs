// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the toast queue.

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, TextRole as _, button::Button, h_flex, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, Keystroke, ParentElement as _, Render, Styled as _, Task, Window, div, px,
};
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::toast_queue::{Toast, ToastQueue};

/// A report card whose four actions each leave a notice: saving, deleting
/// with an undo, uploading with a spinner that settles into a done notice,
/// and a sync that fails and stays until closed. Notices fold under the
/// newest and open out under the pointer.
pub struct ToastQueueStory {
    queue: Entity<ToastQueue>,
    /// Holds the key that jumps to the notices while focus is in the story.
    focus: FocusHandle,
    _upload: Option<Task<()>>,
}

impl ToastQueueStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let queue = cx.new(|cx| {
                let mut queue = ToastQueue::new().stacked(true);
                if let Ok(key) = Keystroke::parse("f8") {
                    queue = queue.jump_key(key);
                }
                queue.push(
                    Toast::new(Tone::Success, "Draft saved")
                        .body("Q3 Board Report · all changes kept"),
                    cx,
                );
                queue.push(
                    Toast::new(Tone::Neutral, "File moved to trash")
                        .icon(IconName::Delete)
                        .body("Budget-2027.xlsx")
                        .action("Undo"),
                    cx,
                );
                queue
            });
            Self {
                queue,
                focus: cx.focus_handle(),
                _upload: None,
            }
        })
    }

    fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        self.queue.update(cx, |queue, cx| queue.push(toast, cx));
    }
}

impl Story for ToastQueueStory {
    fn title() -> &'static str {
        "Toast queue"
    }

    fn description() -> &'static str {
        "Short notices that stack in a corner, leave on their own, wait under the pointer, and can carry one action."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ToastQueueStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (line, quiet, fill) = (theme.border, theme.muted_foreground, theme.background);
        let action = |id: &'static str, icon: AssetIcon, label: &'static str| {
            Button::new(id)
                .outline()
                .w_full()
                .h(px(32.))
                .icon(Icon::new(icon).size(px(14.)))
                .accessibility_label(label)
                // A size up from the button's own label, as in a menu of
                // actions.
                .child(div().text_size(px(14.)).child(label))
                // Keeps the icon and label at the start, as a list of actions.
                .child(div().flex_1())
        };
        let actions = div()
            .grid()
            .grid_cols(2)
            .gap_2()
            .child(
                action("save", AssetIcon::Save, "Save draft").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.push(
                            Toast::new(Tone::Success, "Draft saved")
                                .body("Q3 Board Report · all changes kept"),
                            cx,
                        );
                    },
                )),
            )
            .child(
                action("delete", AssetIcon::TrashCan, "Delete file").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.push(
                            Toast::new(Tone::Neutral, "File moved to trash")
                                .icon(IconName::Delete)
                                .body("Budget-2027.xlsx")
                                .action("Undo"),
                            cx,
                        );
                    },
                )),
            )
            .child(
                action("upload", AssetIcon::Upload, "Upload report").on_click(cx.listener(
                    |this, _, _, cx| {
                        let id = this.queue.update(cx, |queue, cx| {
                            queue.push(
                                Toast::new(Tone::Info, "Uploading the report")
                                    .body("Q3 Board Report, 2.4 MB")
                                    .loading(true),
                                cx,
                            )
                        });
                        let queue = this.queue.clone();
                        this._upload = Some(cx.spawn(async move |_, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(1_600))
                                .await;
                            queue.update(cx, |queue, cx| {
                                queue.update(
                                    id,
                                    Toast::new(Tone::Success, "Report uploaded")
                                        .body("Shared with Finance"),
                                    cx,
                                );
                            });
                        }));
                    },
                )),
            )
            .child(
                action("sync", AssetIcon::Renew, "Sync").on_click(cx.listener(|this, _, _, cx| {
                    this.push(
                        Toast::new(Tone::Danger, "Sync failed")
                            .body("The drive asked to sign in again."),
                        cx,
                    );
                })),
            );
        let queue = self.queue.clone();
        v_flex()
            .track_focus(&self.focus)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "f8" && !event.keystroke.modifiers.modified() {
                    queue.update(cx, |queue, cx| queue.focus(window, cx));
                    cx.stop_propagation();
                }
            })
            .w_full()
            .items_center()
            .py_8()
            .child(
                v_flex()
                    .w(px(360.))
                    .gap_3()
                    .p_3()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(line)
                    .bg(fill)
                    .child(
                        h_flex()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(36.))
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(line)
                                    .text_color(quiet)
                                    .child(Icon::new(AssetIcon::Document).size(px(16.))),
                            )
                            .child(
                                v_flex()
                                    .child(div().text_base().child("Q3 Board Report"))
                                    .child(
                                        div()
                                            .text_body()
                                            .text_color(quiet)
                                            .child("Finance · edited 2 min ago"),
                                    ),
                            ),
                    )
                    .child(actions),
            )
            .child(
                div()
                    .w(px(360.))
                    .mt_3()
                    .flex()
                    .justify_center()
                    .child(self.queue.clone()),
            )
    }
}
