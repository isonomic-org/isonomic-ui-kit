// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Size,
    StatefulInteractiveElement as _, StyleRefinement, Styled, StyledImage as _, Window, div, img,
    prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::{ElementExt as _, LayoutDirection, PressableExt as _, TestSupportExt as _};

use super::{
    CONTEXT,
    layout::{self, Row},
    mount::Mount,
};
use crate::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    actions::{SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight, SelectUp},
    look,
    picture::PictureLoad,
};

/// The space between tiles.
const GAP: Pixels = px(6.);

/// The height rows are kept close to unless another is asked for.
const ROW_HEIGHT: Pixels = px(200.);

type BuildElement = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ClickHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(Clone)]
enum Content {
    Image(ImageSource),
    Element(BuildElement),
}

/// One tile of an [`ImageWall`].
#[derive(Clone)]
pub struct ImageWallItem {
    content: Content,
    ratio: Option<f32>,
    alt: SharedString,
}

impl ImageWallItem {
    /// A tile showing a picture. `alt` describes it for screen readers.
    pub fn image(source: impl Into<ImageSource>, alt: impl Into<SharedString>) -> Self {
        Self {
            content: Content::Image(source.into()),
            ratio: None,
            alt: alt.into(),
        }
    }

    /// A tile showing anything else, such as a clip or a file, `ratio` times
    /// as wide as it is high. `build` is called only while the tile is near
    /// the part that shows.
    pub fn element<E: IntoElement>(
        ratio: f32,
        alt: impl Into<SharedString>,
        build: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            content: Content::Element(Rc::new(move |window, cx| {
                build(window, cx).into_any_element()
            })),
            ratio: Some(ratio),
            alt: alt.into(),
        }
    }

    /// The picture's width and height, in any unit. Give them when they are
    /// known: the tile then has its shape from the start, where it would
    /// otherwise be square until the picture is loaded.
    pub fn dimensions(mut self, width: f32, height: f32) -> Self {
        self.ratio = Some(width / height);
        self
    }
}

/// Pictures of mixed shapes in rows that fill the width.
///
/// Every row is as wide as the wall, and its height is close to
/// [`ImageWall::row_height`], so pictures keep their own shape and their order.
/// Only a very long or very tall one is cropped.
///
/// The wall is as high as its rows. Put a long one in a container that
/// scrolls: only the tiles near the part that shows are drawn, and only their
/// pictures are in memory.
///
/// With [`ImageWall::on_click`] the tiles are buttons and the wall is one tab
/// stop: the arrow keys, Home and End move between tiles, and Enter or Space
/// presses one.
#[derive(IntoElement)]
pub struct ImageWall {
    id: ElementId,
    items: Rc<[ImageWallItem]>,
    row_height: Pixels,
    label: Option<SharedString>,
    scroll_handle: Option<ScrollHandle>,
    on_click: Option<ClickHandler>,
    style: StyleRefinement,
}

impl ImageWall {
    /// An empty wall with rows close to 200 pixels high.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Rc::new([]),
            row_height: ROW_HEIGHT,
            label: None,
            scroll_handle: None,
            on_click: None,
            style: StyleRefinement::default(),
        }
    }

    /// The tiles. Keep them in an `Rc<[ImageWallItem]>` when there are many,
    /// so that drawing again does not copy them.
    pub fn items(mut self, items: impl Into<Rc<[ImageWallItem]>>) -> Self {
        self.items = items.into();
        self
    }

    /// The height rows are kept close to.
    pub fn row_height(mut self, height: impl Into<Pixels>) -> Self {
        self.row_height = height.into().max(px(1.));
        self
    }

    /// Name the wall for screen readers, such as "Results".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The handle of the container the wall scrolls in, so that moving with
    /// the keyboard brings the tile into view.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    /// Called with a tile's index when it is pressed.
    pub fn on_click(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for ImageWall {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The rows of one frame, for the keys to move through.
struct Placed {
    rows: Vec<Row>,
    ratios: Vec<f32>,
}

impl RenderOnce for ImageWall {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mount = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "wall".into()),
            cx,
            |_, cx| Mount::new(cx),
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let total = self.items.len();
        let (width, near, active, focus_handle, cache) = {
            let mount = mount.read(cx);
            (
                mount.width,
                mount.near.clone(),
                mount.active.min(total.saturating_sub(1)),
                mount.focus_handle.clone(),
                mount.cache.clone(),
            )
        };

        let ratios: Vec<f32> = {
            let cache = cache.read(cx);
            let ratio = |item: &ImageWallItem| {
                item.ratio.or_else(|| match &item.content {
                    Content::Image(source) => {
                        let pixels = cache.pixels(source)?;
                        Some(pixels.width / pixels.height)
                    }
                    Content::Element(_) => None,
                })
            };
            self.items
                .iter()
                .map(|item| layout::tile_ratio(ratio(item)))
                .collect()
        };
        let rows = layout::rows(&ratios, width, self.row_height, GAP);
        let height = rows.last().map_or(px(0.), Row::bottom);
        let mut shown: Vec<(usize, Bounds<Pixels>)> = Vec::new();
        let visible = layout::visible(&rows, near.start, near.end);
        for (ix, row) in rows.iter().enumerate() {
            // The tile with the keyboard stays, so scrolling does not lose it.
            let drawn = visible.contains(&ix);
            let focused = self.on_click.is_some() && row.tiles.contains(&active);
            if drawn || focused {
                shown.extend(row.tiles.clone().zip(layout::tiles(row, &ratios, GAP)));
            }
        }

        let pictures = load(&self.items, &shown, self.row_height, &cache, window, cx);
        let focused = focus_handle.is_focused(window) && window.last_input_was_keyboard();
        let tiles: Vec<AnyElement> = shown
            .into_iter()
            .zip(pictures)
            .map(|((ix, place), picture)| {
                let item = &self.items[ix];
                let content = content(item, picture, place.size, window, cx);
                tile(ix, place, rtl, cx)
                    .aria_label(item.alt.clone())
                    .aria_position_in_set(ix + 1)
                    .aria_size_of_set(total)
                    .child(content)
                    .map(|this| match &self.on_click {
                        None => this.role(Role::Image).into_any_element(),
                        Some(on_click) => {
                            let (mount, on_click) = (mount.clone(), on_click.clone());
                            this.role(Role::Button)
                                .test_support()
                                .when(ix == active, |this| {
                                    this.track_focus(&focus_handle.clone().tab_stop(true))
                                })
                                .pressable(true)
                                // The picture covers any fill, so the tile dims.
                                .hover(|style| style.opacity(0.9))
                                .active(|style| style.opacity(0.8))
                                .on_click(move |_, window, cx| {
                                    mount.update(cx, |mount, cx| mount.activate(ix, window, cx));
                                    on_click(&ix, window, cx);
                                })
                                .when(ix == active && focused, |this| {
                                    this.child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .rounded(cx.theme().radius)
                                            .border_2()
                                            .border_color(cx.theme().ring),
                                    )
                                })
                                .into_any_element()
                        }
                    })
            })
            .collect();

        let measured = mount.clone();
        let pressable = self.on_click.is_some() && total > 0;
        div()
            .id(self.id)
            .role(Role::List)
            .when_some(self.label, |this, label| this.aria_label(label))
            .test_support()
            .relative()
            .w_full()
            .h(height)
            .when(pressable, |this| {
                let placed = Rc::new(Placed { rows, ratios });
                keys(this, &mount, placed, self.scroll_handle, rtl)
            })
            .refine_style(&self.style)
            .on_prepaint(move |wall, window, cx| {
                let shown = window.content_mask().bounds;
                measured.update(cx, |mount, cx| mount.measure(wall, shown, window, cx));
            })
            .children(tiles)
    }
}

/// The pictures of the tiles to draw, in their order; none for a tile that
/// shows something else.
fn load(
    items: &[ImageWallItem],
    shown: &[(usize, Bounds<Pixels>)],
    row_height: Pixels,
    cache: &Entity<crate::picture::PictureCache>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Option<PictureLoad>> {
    let source = |ix: usize| match &items[ix].content {
        Content::Image(source) => Some(source),
        Content::Element(_) => None,
    };
    let tile = layout::largest_tile(row_height).map(|side| f32::from(side) * window.scale_factor());
    cache.update(cx, |cache, cx| {
        cache.reduce_to_cover(tile, window, cx);
        cache.keep_only(shown.iter().filter_map(|(ix, _)| source(*ix)), window, cx);
        shown
            .iter()
            .map(|(ix, _)| source(*ix).map(|source| cache.load(source, window, cx)))
            .collect()
    })
}

fn tile(ix: usize, place: Bounds<Pixels>, rtl: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    div()
        .id(ix)
        .absolute()
        .top(place.origin.y)
        .map(|this| match rtl {
            true => this.right(place.origin.x),
            false => this.left(place.origin.x),
        })
        .w(place.size.width)
        .h(place.size.height)
        .rounded(cx.theme().radius)
        .overflow_hidden()
        .bg(cx.theme().muted)
}

fn content(
    item: &ImageWallItem,
    picture: Option<PictureLoad>,
    tile: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match (&item.content, picture) {
        (Content::Element(build), _) => build(window, cx),
        (_, Some(PictureLoad::Ready(picture))) => {
            let pixels = picture.pixels;
            let ratio = pixels.width / pixels.height.max(1.);
            let width = f32::from(tile.width).max(f32::from(tile.height) * ratio);
            let image = picture.for_width(width * window.scale_factor());
            img(image.clone())
                // An animation keeps its place under this id.
                .id(("picture", image.id.0))
                .size_full()
                .rounded(cx.theme().radius)
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        }
        (_, Some(PictureLoad::Failed)) => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(look::ink::subtle(cx))
            .child(Icon::new(IconName::NoImage).large())
            .into_any_element(),
        (_, Some(PictureLoad::Loading) | None) => div().into_any_element(),
    }
}

/// Moves between tiles, bringing the one moved to into view.
fn keys<E: gpui::InteractiveElement>(
    wall: E,
    mount: &Entity<Mount>,
    placed: Rc<Placed>,
    scroll_handle: Option<ScrollHandle>,
    rtl: bool,
) -> E {
    let count = placed.ratios.len();
    let go = {
        let (mount, placed) = (mount.clone(), placed.clone());
        Rc::new(
            move |to: &dyn Fn(usize) -> Option<usize>, window: &mut Window, cx: &mut App| {
                let from = mount.read(cx).active.min(count - 1);
                let Some(tile) = to(from) else {
                    return cx.propagate();
                };
                mount.update(cx, |mount, cx| mount.activate(tile, window, cx));
                let row = placed.rows.iter().find(|row| row.tiles.contains(&tile));
                if let (Some(row), Some(handle)) = (row, &scroll_handle) {
                    mount.read(cx).reveal(row, handle);
                }
            },
        )
    };
    let step = move |forward: bool, from: usize| match forward {
        true => (from + 1 < count).then_some(from + 1),
        false => from.checked_sub(1),
    };
    let beside = move |from: usize, below: bool| {
        layout::beside(&placed.rows, &placed.ratios, GAP, from, below)
    };
    let above = beside.clone();
    let [left, right, up, down, first, last] = std::array::from_fn(|_| go.clone());
    wall.key_context(CONTEXT)
        .on_action(move |_: &SelectLeft, window, cx| left(&|from| step(rtl, from), window, cx))
        .on_action(move |_: &SelectRight, window, cx| right(&|from| step(!rtl, from), window, cx))
        .on_action(move |_: &SelectUp, window, cx| up(&|from| above(from, false), window, cx))
        .on_action(move |_: &SelectDown, window, cx| down(&|from| beside(from, true), window, cx))
        .on_action(move |_: &SelectFirst, window, cx| first(&|_| Some(0), window, cx))
        .on_action(move |_: &SelectLast, window, cx| last(&|_| Some(count - 1), window, cx))
}
