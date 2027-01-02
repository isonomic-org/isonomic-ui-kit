// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, DefiniteLength, Edges, ElementId, Entity, Global, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Rems, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, TextAlign, TouchPhase,
    Window, div, px, relative,
};

use crate::button::{Button, ButtonRounded, ButtonVariants as _};
use crate::input::clear_button;
use crate::native_menu::NativeMenu;
use crate::spinner::Spinner;
use crate::touch_selection::{EditMenuItem, TouchSelectionOverlay};
use crate::{ActiveTheme, v_flex};
use crate::{IconName, Size};
use crate::{RoleOverride, Selectable, StyledExt, h_flex};
use crate::{Sizable, StyleSized};
use isonomic_ui_base::InputBase as BaseInput;
use isonomic_ui_base::{LayoutDirection, LogicalStyledExt as _};
use rust_i18n::t;

use super::state::{TextInputState, sync_focused_input_registry};
use super::{InputContentType, InputState, sync_native_content_type};

/// Set when the platform draws the touch selection UI of a focused input.
#[derive(Default)]
struct NativeTouchSelection(bool);

/// Let the platform draw the touch selection UI of a focused [`Input`]: the
/// selection handles and the edit menu a long press leaves behind.
///
/// Use it on a host that already shows its own text UI over the window, such
/// as Android's floating toolbar and drag handles. The long press still
/// selects a word; the platform follows that selection and drives it back
/// through the window's input handler. Selections in plain text, outside an
/// input, keep the handles and menu drawn here.
pub fn set_native_touch_selection(enabled: bool, cx: &mut App) {
    cx.set_global(NativeTouchSelection(enabled));
    cx.refresh_windows();
}

fn is_native_touch_selection(cx: &App) -> bool {
    cx.try_global::<NativeTouchSelection>()
        .is_some_and(|native| native.0)
}

fn accessibility_role(
    is_multi_line: bool,
    content_type: Option<InputContentType>,
    role: RoleOverride,
) -> Option<Role> {
    role.resolve(|| {
        if is_multi_line {
            return Role::MultilineTextInput;
        }

        match content_type {
            None => Role::TextInput,
            Some(InputContentType::TelephoneNumber) => Role::PhoneNumberInput,
            Some(InputContentType::EmailAddress) => Role::EmailInput,
            Some(InputContentType::Url) => Role::UrlInput,
            Some(InputContentType::Password | InputContentType::NewPassword) => Role::PasswordInput,
            Some(InputContentType::DateTime) => Role::DateTimeInput,
            Some(InputContentType::Birthdate) => Role::DateInput,
            Some(
                InputContentType::Name
                | InputContentType::NamePrefix
                | InputContentType::GivenName
                | InputContentType::MiddleName
                | InputContentType::FamilyName
                | InputContentType::NameSuffix
                | InputContentType::Nickname
                | InputContentType::JobTitle
                | InputContentType::OrganizationName
                | InputContentType::Location
                | InputContentType::FullStreetAddress
                | InputContentType::StreetAddressLine1
                | InputContentType::StreetAddressLine2
                | InputContentType::AddressCity
                | InputContentType::AddressState
                | InputContentType::AddressCityAndState
                | InputContentType::Sublocality
                | InputContentType::CountryName
                | InputContentType::PostalCode
                | InputContentType::CreditCardNumber
                | InputContentType::CreditCardName
                | InputContentType::CreditCardGivenName
                | InputContentType::CreditCardMiddleName
                | InputContentType::CreditCardFamilyName
                | InputContentType::CreditCardSecurityCode
                | InputContentType::CreditCardExpiration
                | InputContentType::CreditCardExpirationMonth
                | InputContentType::CreditCardExpirationYear
                | InputContentType::CreditCardType
                | InputContentType::Username
                | InputContentType::OneTimeCode
                | InputContentType::ShipmentTrackingNumber
                | InputContentType::FlightNumber
                | InputContentType::BirthdateDay
                | InputContentType::BirthdateMonth
                | InputContentType::BirthdateYear
                | InputContentType::CellularEid
                | InputContentType::CellularImei,
            ) => Role::TextInput,
        }
    })
}

fn exposes_accessibility_value(content_type: Option<InputContentType>) -> bool {
    !matches!(
        content_type,
        Some(InputContentType::Password | InputContentType::NewPassword)
    )
}

/// The fill of an invalid field. The default fills are opaque, so this is
/// the usual fill; a theme that sets a translucent one has it laid onto the
/// page colour and the resting ring, so the danger ring's shadow cannot show
/// through as a red slab instead of an edge.
pub(crate) fn invalid_fill(cx: &App) -> Hsla {
    let fill = cx.theme().input_background();
    if fill.a >= 1. {
        return fill;
    }
    let rest = crate::look::surface::field(cx)
        .first()
        .map(|ring| ring.color)
        .unwrap_or(cx.theme().transparent);
    cx.theme().background.blend(rest).blend(fill)
}

/// Returns `(background, foreground)` colors for input-like components.
pub(crate) fn input_style(disabled: bool, cx: &App) -> (Hsla, Hsla) {
    if disabled {
        (
            // A disabled field sits back as a faint wash, not a grey slab. The
            // wash is laid onto the page colour so the fill is opaque: a
            // translucent one lets the field's ring shadow show through as a
            // grey slab.
            cx.theme().background.blend(if cx.theme().mode.is_dark() {
                gpui::hsla(0., 0., 1., 0.015)
            } else {
                gpui::hsla(0., 0., 0., 0.02)
            }),
            cx.theme().muted_foreground,
        )
    } else {
        (cx.theme().input_background(), cx.theme().foreground)
    }
}

/// A text input element bind to an [`InputState`].
#[derive(IntoElement)]
pub struct Input {
    token_renderer: Option<isonomic_ui_base::input::InlineTokenRenderer>,
    token_click_listener: Option<isonomic_ui_base::input::InlineTokenClickListener>,
    token_hover_listener: Option<isonomic_ui_base::input::InlineTokenHoverListener>,
    id: Option<ElementId>,
    state: TextInputState,
    style: StyleRefinement,
    size: Size,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    height: Option<DefiniteLength>,
    appearance: bool,
    placeholder_color: Option<Box<Hsla>>,
    cleanable: bool,
    search: bool,
    invalid: bool,
    description: Option<SharedString>,
    mask_toggle: bool,
    disabled: bool,
    readonly: bool,
    bordered: bool,
    focus_bordered: bool,
    tab_index: isize,
    selected: bool,
    content_type: Option<InputContentType>,
    role: RoleOverride,
    accessibility_id: Option<SharedString>,
    aria_label: Option<SharedString>,
    a11y_node: Option<std::rc::Rc<isonomic_ui_base::input::InputNodeBuilder>>,
    gutter_style: isonomic_ui_base::input::GutterStyle,

    /// An optional context menu builder to allow a custom context menu on the input.
    ///
    /// If set, this overrides the built-in context menu.
    context_menu_builder: Option<Rc<dyn Fn(NativeMenu, &mut Window, &mut App) -> NativeMenu>>,

    /// An optional paste handler. If set, it is invoked with the clipboard item
    /// before the default text insertion. Return `true` if handled.
    paste_handler: Option<Rc<dyn Fn(&gpui::ClipboardItem, &mut Window, &mut App) -> bool>>,
}

/// The text alignment of the start edge in the global layout direction.
fn start_text_align(cx: &App) -> TextAlign {
    if LayoutDirection::global(cx).is_rtl() {
        TextAlign::Right
    } else {
        TextAlign::Left
    }
}

mod events;
mod render;
mod render_touch;
mod state;

#[cfg(test)]
mod tests;
