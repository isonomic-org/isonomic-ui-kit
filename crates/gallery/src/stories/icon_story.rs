// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable,
    button::{Button, ButtonVariant, ButtonVariants},
    dock::PanelControl,
    h_flex,
    menu::{DropdownMenu as _, PopupMenuItem},
    neutral_500, v_flex,
};
use isonomic_ui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement, Render,
    Styled, Window, px, radians,
};

use crate::section;

const SEARCH_SVG: &[u8] = include_bytes!("../../../assets/assets/icons/search.svg");
const ARROW_SVG: &[u8] = include_bytes!("../../../assets/assets/icons/arrow-up.svg");
const LOADER_SVG: &[u8] = include_bytes!("../../../assets/assets/icons/loader-circle.svg");

struct Search;

impl From<Search> for Icon {
    fn from(_: Search) -> Self {
        Icon::default().data(SEARCH_SVG)
    }
}

pub struct IconStory {
    focus_handle: isonomic_ui::FocusHandle,
    arrow: Icon,
    arrow_view: Entity<Icon>,
    message: &'static str,
}

impl IconStory {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let arrow = Icon::default()
            .data(ARROW_SVG)
            .rotate(radians(std::f32::consts::FRAC_PI_2))
            .large();
        Self {
            focus_handle: cx.focus_handle(),
            arrow_view: arrow.clone().view(cx),
            arrow,
            message: "Choose a button or menu item to try the icon slots.",
        }
    }

    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }
}

impl super::Story for IconStory {
    fn title() -> &'static str {
        "Icon"
    }

    fn description() -> &'static str {
        "The bundled icon set"
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }

    fn zoomable() -> Option<PanelControl> {
        None
    }
}

impl Focusable for IconStory {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for IconStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        v_flex()
            .items_center()
            .gap_6()
            .child(
                section("SVG bytes")
                    .description(
                        "Embedded icons share the same sizing, colors, and loading behavior.",
                    )
                    .max_w(isonomic_ui::rems(30.))
                    .child(
                        v_flex()
                            .min_w_0()
                            .max_w_full()
                            .gap_3()
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .flex_wrap()
                                    .gap_4()
                                    .child(Icon::default().data(SEARCH_SVG).small())
                                    .child(
                                        Icon::default()
                                            .data(SEARCH_SVG)
                                            .large()
                                            .text_color(cx.theme().primary),
                                    )
                                    .child(
                                        Button::new("embedded-search")
                                            .icon(Search)
                                            .label("Search")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.message = "Search selected from the button.";
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("embedded-loading")
                                            .icon(Search)
                                            .loading_icon(Icon::default().data(LOADER_SVG))
                                            .loading(true)
                                            .label("Searching"),
                                    )
                                    .child(
                                        Button::new("embedded-menu")
                                            .label("Actions")
                                            .dropdown_menu(move |menu, window, _| {
                                                menu.item(
                                                    PopupMenuItem::new("Search")
                                                        .icon(Search)
                                                        .on_click(window.listener_for(
                                                        &view,
                                                        |this, _, _, cx| {
                                                            this.message =
                                                                "Search selected from the menu.";
                                                            cx.notify();
                                                        },
                                                    )),
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                isonomic_ui::div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.message),
                            ),
                    ),
            )
            .child(
                section("Cloning and views")
                    .description("Both arrows retain their SVG bytes and 90° rotation.")
                    .w(isonomic_ui::rems(30.))
                    .child(h_flex().gap_4().child("Clone").child(self.arrow.clone()))
                    .child(
                        h_flex()
                            .gap_4()
                            .child("Entity")
                            .child(self.arrow_view.clone()),
                    ),
            )
            .child(
                section("Icons")
                    .description("Common interface symbols from the bundled icon set.")
                    .w(px(480.))
                    .text_lg()
                    .child(IconName::Info)
                    .child(IconName::Map)
                    .child(IconName::Bot)
                    .child(IconName::Github)
                    .child(IconName::Calendar)
                    .child(IconName::Globe)
                    .child(IconName::Heart),
            )
            .child(
                section("Carbon compatibility names")
                    .description(
                        "Existing names on the left and the matching catalog names on the right.",
                    )
                    .w(px(480.))
                    .child(
                        v_flex().gap_2().children(
                            [
                                (CatalogIcon::Inbox, CatalogIcon::Email),
                                (CatalogIcon::HeartOff, CatalogIcon::FavoriteHalf),
                                (CatalogIcon::StarOff, CatalogIcon::StarHalf),
                                (CatalogIcon::Frame, CatalogIcon::FitToScreen),
                                (CatalogIcon::MemoryStick, CatalogIcon::DataVolume),
                                (CatalogIcon::Replace, CatalogIcon::Replicate),
                                (CatalogIcon::HardDrive, CatalogIcon::VmdkDisk),
                                (CatalogIcon::Loader, CatalogIcon::Fade),
                                (CatalogIcon::Sparkles, CatalogIcon::MagicWand),
                            ]
                            .map(|(name, drawing)| {
                                h_flex()
                                    .gap_2()
                                    .child(Icon::new(name))
                                    .child(format!("{name:?}"))
                                    .child(Icon::new(drawing))
                                    .child(format!("{drawing:?}"))
                            }),
                        ),
                    ),
            )
            .child(
                section("Color")
                    .description("Icons inherit semantic foreground colors.")
                    .w(px(480.))
                    .child(
                        Icon::new(IconName::Maximize)
                            .size_6()
                            .text_color(cx.theme().green),
                    )
                    .child(
                        Icon::new(IconName::Minimize)
                            .size_6()
                            .text_color(cx.theme().red),
                    ),
            )
            .child(
                section("Icon Buttons")
                    .description("Icons can be used as compact button content.")
                    .w(px(480.))
                    .child(
                        h_flex()
                            .gap_4()
                            .child(
                                Button::new("like1")
                                    .accessibility_label("Like (gray heart)")
                                    .icon(
                                        Icon::new(IconName::Heart)
                                            .text_color(neutral_500())
                                            .size_6(),
                                    )
                                    .with_variant(ButtonVariant::Ghost),
                            )
                            .child(
                                Button::new("like2")
                                    .accessibility_label("Remove like")
                                    .icon(
                                        Icon::new(IconName::HeartOff)
                                            .text_color(cx.theme().red)
                                            .size_6(),
                                    )
                                    .with_variant(ButtonVariant::Ghost),
                            )
                            .child(
                                Button::new("like3")
                                    .accessibility_label("Like (green heart)")
                                    .icon(
                                        Icon::new(IconName::Heart)
                                            .text_color(cx.theme().green)
                                            .size_6(),
                                    )
                                    .with_variant(ButtonVariant::Ghost),
                            ),
                    ),
            )
            .child(
                section("Map and drawing tools")
                    .description("Carbon artwork under the existing tool names.")
                    .child(
                        h_flex().flex_wrap().gap_3().children(
                            [
                                ("Compass", CatalogIcon::CompassNeedle),
                                ("Resize", CatalogIcon::ResizeCorner),
                                ("Laser pointer", CatalogIcon::LaserPointer),
                                ("Trapezoid", CatalogIcon::TrapezoidOutline),
                            ]
                            .map(|(label, icon)| {
                                h_flex().gap_1().child(Icon::new(icon)).child(label)
                            }),
                        ),
                    ),
            )
            .child(
                section("Custom Size")
                    .description("Explicit dimensions support dense controls and counters.")
                    .w(px(480.))
                    .child(
                        Button::new("button-with-size")
                            .outline()
                            .size_5()
                            .small()
                            .px_0()
                            .label("10"),
                    ),
            )
    }
}

#[cfg(test)]
#[isonomic_ui::test]
fn icon_buttons_have_names_and_stay_inside_the_example(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::{component::Root, size, test::TestWindowExt as _};

    cx.update(|cx| {
        isonomic_ui::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let story = IconStory::view(window, cx);
        Root::new(story, window, cx)
    });
    for width in [328., 928.] {
        cx.simulate_resize(size(px(width), px(900.)));
        cx.update(|window, cx| {
            window.render_frame(cx);
            for id in ["embedded-search", "embedded-loading", "embedded-menu"] {
                let control = window.find(id).bounds();
                assert!(control.left() >= px(0.) && control.right() <= px(width));
            }
            for (id, name) in [
                ("like1", "Like (gray heart)"),
                ("like2", "Remove like"),
                ("like3", "Like (green heart)"),
            ] {
                assert_eq!(window.find(id).label(), Some(name));
            }
        });
    }
}
