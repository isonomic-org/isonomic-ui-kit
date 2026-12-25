// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use isonomic_ui_base::TestSupportExt as _;
use rust_i18n::t;

use crate::{ActiveTheme as _, StyledExt as _, copy_button::CopyButton, h_flex, tooltip::Tooltip};

/// Shortens an address in the middle, keeping `head` characters after any
/// `0x` and the last `tail`: with 4 and 4, `0x3f9a61c2…` becomes
/// "0x3f9a…c2e0". An
/// address already that short is returned whole.
pub fn shorten_address(address: &str, head: usize, tail: usize) -> String {
    let (prefix, body) = match address.strip_prefix("0x") {
        Some(body) => ("0x", body),
        None => ("", address),
    };
    let chars: Vec<char> = body.chars().collect();
    if chars.len() <= head + tail + 1 {
        return address.to_string();
    }
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{prefix}{start}…{end}")
}

/// Writes an address in groups of four after any `0x`, so a person can
/// check it piece by piece: "0x7c41 e9a2 d05b …".
pub fn group_address(address: &str) -> String {
    let (prefix, body) = match address.strip_prefix("0x") {
        Some(body) => ("0x", body),
        None => ("", address),
    };
    let chars: Vec<char> = body.chars().collect();
    let groups: Vec<String> = chars
        .chunks(4)
        .map(|group| group.iter().collect())
        .collect();
    format!("{prefix}{}", groups.join(" "))
}

/// An account or wallet address, shortened in the middle, with a button
/// that copies the whole of it.
///
/// The full address shows in a tooltip. A screen reader hears "Address
/// ending in C2E0" with the whole address as its description, and the
/// button is "Copy address".
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use isonomic_ui::component::wallet::AddressChip;
///
/// let _ = AddressChip::new("address", "0x3f9a61c2e07d4b18a9c05e36f2d1b7a4c8e2c2e0");
/// ```
#[derive(IntoElement)]
pub struct AddressChip {
    id: ElementId,
    address: SharedString,
    head: usize,
    tail: usize,
    full: bool,
    copyable: bool,
    on_copied: Option<std::rc::Rc<dyn Fn(SharedString, &mut Window, &mut App)>>,
    style: StyleRefinement,
}

impl AddressChip {
    /// A chip for `address`.
    pub fn new(id: impl Into<ElementId>, address: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            address: address.into(),
            head: 6,
            tail: 6,
            full: false,
            copyable: true,
            on_copied: None,
            style: StyleRefinement::default(),
        }
    }

    /// How many characters to keep at each end. Defaults to 6 and 6.
    ///
    /// Someone can make an address that shares a few characters at each end
    /// with another, so where a person checks where money goes, such as on
    /// a signing sheet, show it [`full`](Self::full).
    pub fn keep(mut self, head: usize, tail: usize) -> Self {
        self.head = head;
        self.tail = tail;
        self
    }

    /// Show the whole address in groups of four, "0x7c41 e9a2 d05b …", so it
    /// can be checked and can wrap. The button still copies it without the
    /// spaces.
    pub fn full(mut self, full: bool) -> Self {
        self.full = full;
        self
    }

    /// Whether the copy button shows. Defaults to `true`.
    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    /// Called with the address once it is on the clipboard, such as to show
    /// "Copied" in a toast.
    pub fn on_copied(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_copied = Some(std::rc::Rc::new(handler));
        self
    }
}

impl Styled for AddressChip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AddressChip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let address = self.address.clone();
        let shown: SharedString = if self.full {
            group_address(&address).into()
        } else {
            shorten_address(&address, self.head, self.tail).into()
        };
        let ending: String = {
            let chars: Vec<char> = address.chars().collect();
            chars[chars.len().saturating_sub(4)..]
                .iter()
                .collect::<String>()
                .to_uppercase()
        };
        let name = t!("AddressChip.label", ending = ending).to_string();
        let tip = address.clone();
        let theme = cx.theme();
        h_flex()
            .id(self.id)
            .role(Role::Group)
            .aria_label(name)
            .aria_description(address.clone())
            .test_support()
            .flex_none()
            .max_w_full()
            .gap_1()
            .pl_2()
            .map(|this| {
                if self.copyable {
                    this.pr_0p5()
                } else {
                    this.pr_2()
                }
            })
            .py_0p5()
            .rounded(theme.radius_lg)
            .bg(theme.muted)
            .border_1()
            .border_color(theme.border)
            .refine_style(&self.style)
            .child(
                div()
                    .id("address-text")
                    .min_w_0()
                    .text_sm()
                    .font_family(theme.mono_font_family.clone())
                    .text_color(theme.foreground)
                    .map(|this| {
                        if self.full {
                            this.whitespace_normal()
                        } else {
                            this.whitespace_nowrap().overflow_hidden().text_ellipsis()
                        }
                    })
                    .when(!self.full, |this| {
                        this.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    })
                    .child(shown),
            )
            .when(self.copyable, |this| {
                this.child(
                    CopyButton::new("copy")
                        .value(address)
                        .accessibility_label(t!("AddressChip.copy").to_string())
                        .tooltip(t!("AddressChip.copy").to_string())
                        .when_some(self.on_copied, |button, handler| {
                            button.on_copied(move |value, window, cx| handler(value, window, cx))
                        }),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{group_address, shorten_address};

    #[test]
    fn groups_in_fours() {
        assert_eq!(group_address("0x7c41e9a2d05b"), "0x7c41 e9a2 d05b");
        assert_eq!(group_address("abcdefghij"), "abcd efgh ij");
        assert_eq!(group_address(""), "");
    }

    #[test]
    fn shortens_in_the_middle() {
        assert_eq!(
            shorten_address("0x3f9a61c2e07d4b18a9c05e36f2d1b7a4c8e2c2e0", 4, 4),
            "0x3f9a…c2e0"
        );
        assert_eq!(shorten_address("abcdefghijkl", 3, 2), "abc…kl");
    }

    #[test]
    fn a_short_address_stays_whole() {
        assert_eq!(shorten_address("0x1234abcd", 4, 4), "0x1234abcd");
        assert_eq!(shorten_address("0x1234abcde", 4, 4), "0x1234abcde");
        assert_eq!(shorten_address("", 4, 4), "");
    }
}
