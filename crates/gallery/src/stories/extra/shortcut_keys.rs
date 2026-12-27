// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the shortcut keys.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};
use isonomic_ui_extra::shortcut_keys::{KeyPlatform, ShortcutKeys};

/// A bookkeeping app's shortcut sheet: a card listing what each shortcut
/// does, with a switch between the Mac and Windows way of writing them.
pub struct ShortcutKeysStory {
    /// 0 for macOS, 1 for Windows.
    platform: usize,
}

impl ShortcutKeysStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { platform: 1 })
    }
}

impl Story for ShortcutKeysStory {
    fn title() -> &'static str {
        "Shortcut keys"
    }

    fn description() -> &'static str {
        "A keyboard shortcut written the way each platform writes it, including sequences and alternatives."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ShortcutKeysStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let platform = if self.platform == 0 {
            KeyPlatform::Mac
        } else {
            KeyPlatform::Windows
        };
        let rows = [
            ("Open the command palette", "mod-k", None),
            ("New invoice", "mod-shift-i", None),
            ("Go to invoices", "g i", None),
            ("Approve the front request", "a", Some("enter")),
            ("Move a step down", "alt-down", None),
            ("Close the panel", "escape", None),
        ];
        let view = cx.entity();
        let switch = SegmentedSwitcher::new(
            "shortcut-platform",
            vec![Segment::new("macOS"), Segment::new("Windows")],
            self.platform,
        )
        .label("Platform")
        .on_select(move |ix, _, cx| {
            view.update(cx, |this, cx| {
                this.platform = ix;
                cx.notify();
            })
        });

        v_flex()
            .w(px(400.))
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(line)
            .bg(theme.background)
            .child(
                h_flex()
                    .justify_between()
                    .px_4()
                    .py_2p5()
                    .border_b_1()
                    .border_color(line)
                    .child(
                        div()
                            .text_eyebrow()
                            .text_color(quiet)
                            .child("KEYBOARD SHORTCUTS"),
                    )
                    .child(switch),
            )
            .child(v_flex().px_4().py_2().children(rows.iter().enumerate().map(
                |(ix, (what, keys, alt))| {
                    let mut shortcut = ShortcutKeys::new(
                        isonomic_ui::ElementId::Name(format!("sheet-{ix}").into()),
                        *keys,
                    )
                    .platform(platform);
                    if let Some(alt) = alt {
                        shortcut = shortcut.or(*alt);
                    }
                    h_flex()
                        .justify_between()
                        .gap_3()
                        .h(px(40.))
                        .child(div().text_body_large().child(*what))
                        .child(shortcut)
                },
            )))
            .child(
                h_flex()
                    .gap_1p5()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(line)
                    .text_caption()
                    .text_color(quiet)
                    .child("Press")
                    .child(ShortcutKeys::new("sheet-help", "?").platform(platform))
                    .child("anytime to open this list"),
            )
    }
}
