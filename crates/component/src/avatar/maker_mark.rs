// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Maker mark: the square that stands for whoever makes a model, a connector
//! or an app.
//!
//! With a logo file (the normal case) the square holds the maker's own
//! logo in its own colours. Without one it shows a monogram: one or two
//! letters on a tint picked from the maker's id, so a maker keeps the same
//! tint wherever it appears and whatever it is called. A logo that fails to
//! load falls back to the monogram too.

use gpui::{
    AnyElement, App, ImageSource, IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce,
    SharedString, StyleRefinement, Styled, StyledImage as _, Window, div, hsla, img, px,
};
use isonomic_ui_base::TestTextExt as _;

use crate::{Icon, Sizable, Size, StyledExt as _, avatar::IdentityColor};

/// What sits behind a maker's logo inside its square.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LogoBackdrop {
    /// The kit's neutral square, light or dark with the theme.
    #[default]
    Auto,
    /// Always a white square, for a logo drawn for light backgrounds.
    Light,
    /// Always a near-black square, for a logo drawn for dark backgrounds.
    Dark,
    /// The logo is itself a filled square and covers the whole mark.
    Full,
}

/// How the mark draws its logo.
#[derive(Clone)]
enum Logo {
    /// A picture in its own colours.
    Picture(ImageSource),
    /// An SVG in the app's assets drawn in one colour, the text colour, for
    /// a maker who asks for its logo in black, white or grey.
    Mono(SharedString),
}

/// The square that stands for a maker: its logo, or its monogram.
///
/// Sizes follow the kit's icon sizes: `xsmall` 16 px (a trigger), `small`
/// 24 px (a row), the default 40 px (a card) and `large` 64 px (a page
/// header). The corner is a quarter of the side.
#[derive(IntoElement, Clone)]
pub struct MakerMark {
    id: SharedString,
    name: Option<SharedString>,
    letters: Option<SharedString>,
    logo: Option<Logo>,
    backdrop: LogoBackdrop,
    size: Size,
    style: StyleRefinement,
}

impl std::fmt::Debug for MakerMark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MakerMark")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("letters", &self.letters)
            .field("has_logo", &self.logo.is_some())
            .field("backdrop", &self.backdrop)
            .field("size", &self.size)
            .finish()
    }
}

impl MakerMark {
    /// A mark for the maker with this id. The id picks the monogram's tint,
    /// so it never changes when the name does.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: None,
            letters: None,
            logo: None,
            backdrop: LogoBackdrop::Auto,
            size: Size::Medium,
            style: StyleRefinement::default(),
        }
    }

    /// The maker's name: the mark's alternative text in UI tests, and
    /// without [`MakerMark::letters`] its first letter is the monogram. The
    /// mark itself is not announced; put the name in the text beside it, as
    /// the catalog card does.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The monogram's one or two letters, set by hand so no two makers in
    /// a list share one. Longer text is cut to two letters.
    pub fn letters(mut self, letters: impl Into<SharedString>) -> Self {
        self.letters = Some(letters.into());
        self
    }

    /// The maker's logo in its own colours: an SVG or a picture, from the
    /// app's assets (`logos/maker.svg`), a file or an address.
    pub fn logo(mut self, source: impl Into<ImageSource>) -> Self {
        self.logo = Some(Logo::Picture(source.into()));
        self
    }

    /// The maker's logo as an SVG in the app's assets, drawn in one colour:
    /// the text colour, or black on a [`LogoBackdrop::Light`] square and
    /// white on a [`LogoBackdrop::Dark`] one. For a maker that asks for its
    /// logo in one colour only, and for black logos that must turn light in
    /// dark mode. Unlike [`MakerMark::logo`], a missing file draws nothing,
    /// so only pass a file the app ships.
    pub fn mono_logo(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(Logo::Mono(path.into()));
        self
    }

    /// What sits behind the logo. [`LogoBackdrop::Auto`] by default.
    pub fn backdrop(mut self, backdrop: LogoBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// Whether the mark has a logo to draw; without one it shows the
    /// monogram.
    pub fn has_logo(&self) -> bool {
        self.logo.is_some()
    }

    /// The letters the monogram shows.
    pub fn monogram(&self) -> SharedString {
        match &self.letters {
            Some(letters) => letters.chars().take(2).collect::<String>().into(),
            None => initial(self.name.as_deref().unwrap_or(&self.id)).into(),
        }
    }
}

/// The first letter or digit of a name, in capitals.
fn initial(name: &str) -> String {
    name.chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().collect())
        .unwrap_or_default()
}

/// The side of the mark at each size.
pub fn maker_mark_size(size: Size) -> Pixels {
    match size {
        Size::XSmall => px(16.),
        Size::Small => px(24.),
        Size::Medium => px(40.),
        Size::Large => px(64.),
        Size::Size(side) => side,
    }
}

/// The share of the side kept clear around a logo.
const LOGO_PADDING: f32 = 0.18;

impl Sizable for MakerMark {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for MakerMark {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The monogram: letters on the maker's tint.
fn monogram(letters: SharedString, side: Pixels, identity: IdentityColor) -> AnyElement {
    div()
        .size_full()
        .rounded(side / 4.)
        .flex()
        .items_center()
        .justify_center()
        .bg(identity.background)
        .text_color(identity.foreground)
        // Letters are 3/8 of the side, never under 9 px.
        .text_size((side * 0.375).max(px(9.)))
        .line_height(gpui::relative(1.))
        .font_medium()
        .child(letters)
        .into_any_element()
}

impl RenderOnce for MakerMark {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = maker_mark_size(self.size);
        let radius = side / 4.;
        let identity = IdentityColor::for_key(&self.id, cx);
        let letters = self.monogram();
        let alt = self.name.clone().unwrap_or_else(|| self.id.clone());

        let (fill, edge, body) = match self.logo {
            None => (
                identity.background,
                identity.border.alpha(0.5),
                monogram(letters, side, identity),
            ),
            Some(logo) => {
                let fill = match self.backdrop {
                    LogoBackdrop::Auto => crate::look::ink::wash(cx),
                    LogoBackdrop::Light => hsla(0., 0., 1., 1.),
                    LogoBackdrop::Dark => hsla(0., 0., 0.09, 1.),
                    LogoBackdrop::Full => gpui::transparent_black(),
                };
                let inset = match self.backdrop {
                    LogoBackdrop::Full => px(0.),
                    _ => side * LOGO_PADDING,
                };
                let body = match logo {
                    Logo::Picture(source) => img(source)
                        .size_full()
                        .object_fit(ObjectFit::Contain)
                        // A file that is missing or broken shows the
                        // monogram over the whole mark, past the logo's
                        // clear space, with the tint's own edge.
                        .with_fallback(move || {
                            div()
                                .absolute()
                                .top(-inset)
                                .left(-inset)
                                .size(side)
                                .rounded(radius)
                                .overflow_hidden()
                                .shadow(vec![gpui::BoxShadow {
                                    color: identity.border.alpha(0.5),
                                    offset: gpui::point(px(0.), px(0.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(0.5),
                                    inset: true,
                                }])
                                .child(monogram(letters.clone(), side, identity))
                                .into_any_element()
                        })
                        .into_any_element(),
                    Logo::Mono(path) => {
                        // Fixed squares get a fixed ink so the logo never
                        // vanishes into them in the other theme.
                        let ink = match self.backdrop {
                            LogoBackdrop::Light => hsla(0., 0., 0.09, 1.),
                            LogoBackdrop::Dark => hsla(0., 0., 1., 1.),
                            LogoBackdrop::Auto | LogoBackdrop::Full => crate::look::ink::strong(cx),
                        };
                        Icon::empty()
                            .path(path)
                            .with_size(Size::Size(side - inset * 2.))
                            .text_color(ink)
                            .into_any_element()
                    }
                };
                let framed = div()
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(inset)
                    .child(body)
                    .into_any_element();
                (fill, crate::look::ink::hairline(cx), framed)
            }
        };

        div()
            .flex_none()
            .size(side)
            .rounded(radius)
            .overflow_hidden()
            .bg(fill)
            .shadow(vec![gpui::BoxShadow {
                color: edge,
                offset: gpui::point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(0.5),
                inset: true,
            }])
            .child(body)
            .refine_style(&self.style)
            .test_alt_text(alt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_monogram_is_the_first_letter_of_the_name() {
        assert_eq!(MakerMark::new("lumen").name("Lumen").monogram(), "L");
        assert_eq!(MakerMark::new("ai2").name("  ai2").monogram(), "A");
        assert_eq!(MakerMark::new("01-ai").monogram(), "0");
    }

    #[test]
    fn letters_set_by_hand_win_and_stop_at_two() {
        let mark = MakerMark::new("mosaic").name("Mosaic").letters("Mos");
        assert_eq!(mark.monogram(), "Mo");
    }

    #[test]
    fn a_mark_without_a_logo_is_a_monogram() {
        assert!(!MakerMark::new("x").has_logo());
        assert!(MakerMark::new("x").logo("logos/x.svg").has_logo());
        assert!(MakerMark::new("x").mono_logo("logos/x.svg").has_logo());
    }

    #[test]
    fn sizes_follow_the_icon_sizes() {
        assert_eq!(maker_mark_size(Size::XSmall), px(16.));
        assert_eq!(maker_mark_size(Size::Small), px(24.));
        assert_eq!(maker_mark_size(Size::Medium), px(40.));
        assert_eq!(maker_mark_size(Size::Large), px(64.));
    }
}
