// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! App directory: a page to browse the apps a workspace can connect, by
//! category, and connect or disconnect each one.
//!
//! The head names the page and counts what is connected. A search field and
//! a filter (all, connected, not connected) sit over the categories, which
//! run as a row on a narrow page and as a side list with counts on a wide
//! one. Apps show as cards in a grid: a tile, the name with a check when the
//! maker is verified, who makes it, two lines on what it does, and the
//! connect button. Connect turns into a quiet "Connecting" while the owner
//! works, then "Connected"; pointing at or focusing a connected button turns
//! it into Disconnect. A short list (the essentials) ends with a card that
//! leads to every app.
//!
//! This is the full browsing page. To pick one service inside a flow, use
//! the integration picker instead.

use std::cell::Cell;
use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use isonomic_ui::component::input::{Input, InputEvent, InputState};
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, hsla, prelude::FluentBuilder as _, px,
};

/// Below this width the cards stack in one column.
const ONE_COLUMN: f32 = 520.;
/// From this width of the cards' own room they run three to a row.
const THREE_COLUMNS: f32 = 600.;
/// From this width the categories move to a side list.
const SIDE_LIST: f32 = 880.;
/// The id of the short list of apps most teams start with.
pub const ESSENTIALS: &str = "essentials";
/// The id of the view of every app.
pub const ALL: &str = "all";

/// A group of apps.
#[derive(Debug, Clone)]
pub struct AppCategory {
    id: SharedString,
    name: SharedString,
    icon: AssetIcon,
}

impl AppCategory {
    /// A category with its name and icon.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        icon: AssetIcon,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon,
        }
    }
}

/// How an app's tile is drawn.
#[derive(Debug, Clone)]
pub enum AppTile {
    /// An icon on a plain tile.
    Icon(AssetIcon),
    /// A white icon on a tile filled with the app's color.
    Filled(AssetIcon, Hsla),
    /// A letter, on the app's color when given.
    Initial(SharedString, Option<Hsla>),
}

/// Where an app's connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectState {
    /// Not connected.
    #[default]
    Off,
    /// Connecting now.
    Busy,
    /// Connected.
    On,
}

/// Which apps the filter shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShowApps {
    /// Every app.
    #[default]
    All,
    /// Connected apps.
    Connected,
    /// Apps not connected.
    NotConnected,
}

impl ShowApps {
    fn word(self) -> &'static str {
        match self {
            ShowApps::All => "All apps",
            ShowApps::Connected => "Connected",
            ShowApps::NotConnected => "Not connected",
        }
    }

    fn icon(self) -> AssetIcon {
        match self {
            ShowApps::All => AssetIcon::Grid,
            ShowApps::Connected => AssetIcon::Link,
            ShowApps::NotConnected => AssetIcon::Unlink,
        }
    }

    fn keeps(self, state: ConnectState) -> bool {
        match self {
            ShowApps::All => true,
            ShowApps::Connected => state == ConnectState::On,
            ShowApps::NotConnected => state != ConnectState::On,
        }
    }
}

/// An app in the directory.
#[derive(Debug, Clone)]
pub struct DirectoryApp {
    id: SharedString,
    name: SharedString,
    vendor: SharedString,
    description: SharedString,
    category: SharedString,
    essential: bool,
    verified: bool,
    tile: AppTile,
    state: ConnectState,
}

impl DirectoryApp {
    /// An app, who makes it, what it does and its category id.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        vendor: impl Into<SharedString>,
        description: impl Into<SharedString>,
        category: impl Into<SharedString>,
    ) -> Self {
        let name = name.into();
        Self {
            id: id.into(),
            tile: AppTile::Initial(name.chars().next().unwrap_or('?').to_string().into(), None),
            name,
            vendor: vendor.into(),
            description: description.into(),
            category: category.into(),
            essential: false,
            verified: false,
            state: ConnectState::Off,
        }
    }

    /// On the short list most teams start with.
    pub fn essential(mut self, essential: bool) -> Self {
        self.essential = essential;
        self
    }

    /// Its maker is verified.
    pub fn verified(mut self, verified: bool) -> Self {
        self.verified = verified;
        self
    }

    /// How its tile is drawn.
    pub fn tile(mut self, tile: AppTile) -> Self {
        self.tile = tile;
        self
    }

    /// Where its connection stands.
    pub fn state(mut self, state: ConnectState) -> Self {
        self.state = state;
        self
    }

    /// The app id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// Where its connection stands.
    pub fn connection(&self) -> ConnectState {
        self.state
    }
}

/// What the directory asks its owner to do.
#[derive(Debug, Clone, PartialEq)]
pub enum AppDirectoryEvent {
    /// Connect this app; it shows as connecting until the owner sets it.
    Connect(SharedString),
    /// Disconnect this app; it shows as not connected at once.
    Disconnect(SharedString),
    /// The "learn more" link was pressed.
    LearnMore,
}

/// Whether an app matches a search, by name, maker or what it does.
pub fn matches(app: &DirectoryApp, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || app.name.to_lowercase().contains(&query)
        || app.vendor.to_lowercase().contains(&query)
        || app.description.to_lowercase().contains(&query)
}

/// The apps a view shows, in order: a category id, [`ESSENTIALS`] or [`ALL`].
pub fn in_view<'a>(
    apps: &'a [DirectoryApp],
    view: &str,
    query: &str,
    show: ShowApps,
) -> Vec<&'a DirectoryApp> {
    apps.iter()
        .filter(|a| {
            (!query.trim().is_empty()
                || view == ALL
                || (view == ESSENTIALS && a.essential)
                || a.category.as_ref() == view)
                && matches(a, query)
                && show.keeps(a.state)
        })
        .collect()
}

/// "1 connected", "3 connected", or "None connected".
pub fn connected_line(apps: &[DirectoryApp]) -> String {
    match apps.iter().filter(|a| a.state == ConnectState::On).count() {
        0 => "None connected".into(),
        n => format!("{n} connected"),
    }
}

/// A browsable directory of apps to connect.
pub struct AppDirectory {
    id: SharedString,
    title: SharedString,
    subtitle: Option<SharedString>,
    learn_more: Option<SharedString>,
    categories: Vec<AppCategory>,
    apps: Vec<DirectoryApp>,
    view: SharedString,
    show: ShowApps,
    search: Entity<InputState>,
    focus: FocusHandle,
    width: Rc<Cell<f32>>,
    _search: Subscription,
}

impl EventEmitter<AppDirectoryEvent> for AppDirectory {}

impl Focusable for AppDirectory {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AppDirectory {
    /// An empty directory; `id` keeps its parts apart from another's.
    pub fn new(id: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search apps"));
        let sub = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            id: id.into(),
            title: "Integrations".into(),
            subtitle: None,
            learn_more: None,
            categories: Vec::new(),
            apps: Vec::new(),
            view: ESSENTIALS.into(),
            show: ShowApps::All,
            search,
            focus: cx.focus_handle(),
            width: Rc::new(Cell::new(0.)),
            _search: sub,
        }
    }

    /// The page title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The line under the title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// A link after the subtitle.
    pub fn learn_more(mut self, label: impl Into<SharedString>) -> Self {
        self.learn_more = Some(label.into());
        self
    }

    /// The categories, in order.
    pub fn categories(mut self, categories: Vec<AppCategory>) -> Self {
        self.categories = categories;
        self
    }

    /// The apps.
    pub fn apps(mut self, apps: Vec<DirectoryApp>) -> Self {
        self.apps = apps;
        self
    }

    /// The view to open on: a category id, [`ESSENTIALS`] or [`ALL`].
    pub fn view(mut self, view: impl Into<SharedString>) -> Self {
        self.view = view.into();
        self
    }

    /// Set where an app's connection stands.
    pub fn set_state(&mut self, app: &str, state: ConnectState, cx: &mut Context<Self>) {
        if let Some(a) = self.apps.iter_mut().find(|a| a.id.as_ref() == app) {
            a.state = state;
            cx.notify();
        }
    }

    /// Open a view: a category id, [`ESSENTIALS`] or [`ALL`].
    pub fn set_view(&mut self, view: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.view = view.into();
        cx.notify();
    }

    /// The view open now.
    pub fn current_view(&self) -> &SharedString {
        &self.view
    }

    /// The apps as they stand.
    pub fn all_apps(&self) -> &[DirectoryApp] {
        &self.apps
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("adir-{}-{part}", self.id).into())
    }

    fn press(&mut self, app: &SharedString, cx: &mut Context<Self>) {
        let Some(a) = self.apps.iter_mut().find(|a| &a.id == app) else {
            return;
        };
        match a.state {
            ConnectState::Off => {
                a.state = ConnectState::Busy;
                cx.emit(AppDirectoryEvent::Connect(app.clone()));
            }
            ConnectState::On => {
                a.state = ConnectState::Off;
                cx.emit(AppDirectoryEvent::Disconnect(app.clone()));
            }
            ConnectState::Busy => {}
        }
        cx.notify();
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn render_tile(&self, tile: &AppTile, size: f32, cx: &App) -> AnyElement {
        let plain = Self::card_fill(cx).blend(look::ink::wash_strong(cx));
        let (fill, ink, ring) = match tile {
            AppTile::Icon(_) | AppTile::Initial(_, None) => {
                (plain, look::ink::strong(cx), look::ink::hairline(cx))
            }
            AppTile::Filled(_, color) | AppTile::Initial(_, Some(color)) => {
                (*color, hsla(0., 0., 1., 1.), hsla(0., 0., 1., 0.1))
            }
        };
        let body = match tile {
            AppTile::Icon(icon) | AppTile::Filled(icon, _) => Icon::new(*icon)
                .size(px((size * 0.53).round()))
                .text_color(ink)
                .into_any_element(),
            AppTile::Initial(letter, _) => div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .child(letter.clone())
                .into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(size))
            .rounded(px(size / 4.))
            .bg(fill)
            .border_1()
            .border_color(ring)
            .child(body)
            .into_any_element()
    }

    fn render_connect(
        &self,
        app: &DirectoryApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = app.id.clone();
        let wrap_key = self.key(format!("connect-wrap-{id}"));
        let (hover, on_hover) =
            look::tracked_hover(wrap_key.clone(), app.state == ConnectState::On, window, cx);
        let armed = app.state == ConnectState::On && hover > 0.5;
        let success = cx.theme().success;
        // Connected reads as green words on a pale green pill.
        let connected = ButtonCustomVariant::new(cx)
            .color(success.opacity(0.5))
            .foreground(success)
            .hover(success.opacity(0.1))
            .active(success.opacity(0.16));
        let button = Button::new(self.key(format!("connect-{id}")))
            .small()
            .map(|b| match app.state {
                ConnectState::Off => b.outline().label("Connect"),
                ConnectState::Busy => b.outline().loading(true).disabled(true).label("Connecting"),
                ConnectState::On if armed => b
                    .danger()
                    .icon(Icon::new(AssetIcon::Unlink))
                    .label("Disconnect"),
                ConnectState::On => b
                    .custom(connected)
                    .icon(Icon::new(AssetIcon::Link))
                    .label("Connected"),
            })
            .accessibility_label(match app.state {
                ConnectState::Off => format!("Connect {}", app.name),
                ConnectState::Busy => format!("Connecting {}", app.name),
                ConnectState::On => format!("{} connected, disconnect", app.name),
            })
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)));
        div()
            .id(wrap_key)
            .flex_none()
            .on_hover(on_hover)
            .child(button)
            .into_any_element()
    }

    fn render_card(
        &self,
        app: &DirectoryApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let card_key = self.key(format!("card-{}", app.id));
        let (hover, on_hover) = look::tracked_hover(card_key.clone(), true, window, cx);
        let connect = self.render_connect(app, window, cx);
        v_flex()
            .id(card_key)
            .test_support()
            .role(Role::Group)
            .aria_label(format!(
                "{}, by {}{}, {}",
                app.name,
                app.vendor,
                if app.verified { ", verified" } else { "" },
                match app.state {
                    ConnectState::Off => "not connected",
                    ConnectState::Busy => "connecting",
                    ConnectState::On => "connected",
                }
            ))
            .min_w_0()
            .p(px(12.))
            .rounded(px(10.))
            .bg(Self::card_fill(cx))
            .shadow(look::mix_shadows(
                &look::surface::resting(cx),
                &look::surface::resting_hover(cx),
                hover,
            ))
            .on_hover(on_hover)
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(self.render_tile(&app.tile, 28., cx))
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap(px(4.))
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(div().min_w_0().truncate().child(app.name.clone()))
                                    .when(app.verified, |d| {
                                        d.child(
                                            Icon::new(AssetIcon::CheckmarkFilled)
                                                .size(px(14.))
                                                .text_color(theme.info),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(format!("By {}", app.vendor)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .mt(px(10.))
                    .mb(px(10.))
                    .min_h(px(32.))
                    .text_caption()
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_color(look::ink::muted(cx))
                    .child(app.description.clone()),
            )
            .child(h_flex().child(connect))
            .into_any_element()
    }

    fn render_discover(&self, cx: &mut Context<Self>) -> AnyElement {
        let fill = Self::card_fill(cx);
        let stack: Vec<AnyElement> = self
            .apps
            .iter()
            .filter(|a| !a.essential)
            .take(3)
            .enumerate()
            .map(|(i, a)| {
                div()
                    .when(i > 0, |d| d.ml(px(-6.)))
                    .rounded(px(7.))
                    .border_2()
                    .border_color(fill)
                    .child(self.render_tile(&a.tile, 24., cx))
                    .into_any_element()
            })
            .collect();
        let more = self.apps.iter().filter(|a| !a.essential).count();
        v_flex()
            .id(self.key("discover"))
            .flex_1()
            .p(px(12.))
            .rounded(px(10.))
            .bg(fill)
            .shadow(look::surface::resting(cx))
            .child(
                h_flex()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child("Discover more"),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(format!("+{more} apps")),
                            ),
                    )
                    .child(h_flex().flex_none().children(stack)),
            )
            .child(div().flex_1().min_h(px(16.)))
            .child(
                h_flex().child(
                    Button::new(self.key("view-all"))
                        .small()
                        .outline()
                        .child(
                            h_flex()
                                .gap(px(4.))
                                .child("View all")
                                .child(Icon::new(AssetIcon::ChevronRight).size(px(12.))),
                        )
                        .accessibility_label(format!("View all {} apps", self.apps.len()))
                        .on_click(cx.listener(|this, _, _, cx| this.set_view(ALL, cx))),
                ),
            )
            .into_any_element()
    }

    fn render_nav(&self, side: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut items: Vec<(SharedString, SharedString, AssetIcon)> = vec![
            (ESSENTIALS.into(), "Essentials".into(), AssetIcon::Star),
            (ALL.into(), "All apps".into(), AssetIcon::Grid),
        ];
        items.extend(
            self.categories
                .iter()
                .map(|c| (c.id.clone(), c.name.clone(), c.icon)),
        );
        let searching = !self.search.read(cx).value().trim().is_empty();
        let buttons: Vec<AnyElement> = items
            .into_iter()
            .map(|(id, name, icon)| {
                let on = !searching && self.view == id;
                let count = in_view(&self.apps, &id, "", ShowApps::All).len();
                let target = id.clone();
                Button::new(self.key(format!("nav-{id}")))
                    .ghost()
                    .small()
                    .icon(Icon::new(icon))
                    .label(name.clone())
                    .toggled(on)
                    // The open category sits on a grey wash.
                    .when(on, |b| b.bg(cx.theme().muted))
                    .when(side, |b| {
                        b.w_full().justify_start().child(
                            div()
                                .ml_auto()
                                .text_size(px(12.))
                                .text_color(look::ink::faint(cx))
                                .child(count.to_string()),
                        )
                    })
                    .accessibility_label(format!("{name}, {count} apps"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.search.update(cx, |s, cx| s.set_value("", window, cx));
                        this.set_view(target.clone(), cx);
                    }))
                    .into_any_element()
            })
            .collect();
        // The arrows walk the categories, like a list.
        let walk = |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            match event.keystroke.key.as_str() {
                "down" | "right" => window.focus_next(cx),
                "up" | "left" => window.focus_prev(cx),
                _ => return,
            }
            cx.stop_propagation();
        };
        if side {
            v_flex()
                .id(self.key("nav"))
                .role(Role::Navigation)
                .aria_label("Categories")
                .on_key_down(walk)
                .w(px(168.))
                .flex_none()
                .gap(px(1.))
                .children(buttons)
                .into_any_element()
        } else {
            // On a narrow page the categories wrap, so every one stays in
            // sight when it takes focus.
            h_flex()
                .id(self.key("nav"))
                .role(Role::Navigation)
                .aria_label("Categories")
                .on_key_down(walk)
                .flex_wrap()
                .gap(px(2.))
                .children(buttons)
                .into_any_element()
        }
    }
}

impl Render for AppDirectory {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width.get();
        let one_column = width > 0. && width < ONE_COLUMN;
        let side = width >= SIDE_LIST;
        let query = self.search.read(cx).value();
        let searching = !query.trim().is_empty();
        let shown: Vec<DirectoryApp> = in_view(&self.apps, &self.view, &query, self.show)
            .into_iter()
            .cloned()
            .collect();
        let heading = if searching {
            "Results".into()
        } else if self.view.as_ref() == ESSENTIALS {
            SharedString::from("Essentials")
        } else if self.view.as_ref() == ALL {
            "All apps".into()
        } else {
            self.categories
                .iter()
                .find(|c| c.id == self.view)
                .map_or_else(|| self.view.clone(), |c| c.name.clone())
        };
        let mut cards: Vec<AnyElement> = shown
            .iter()
            .map(|app| self.render_card(app, window, cx))
            .collect();
        if !searching && self.view.as_ref() == ESSENTIALS && self.show == ShowApps::All {
            cards.push(self.render_discover(cx));
        }
        let entity = cx.entity().downgrade();
        let show = self.show;
        let search_focused =
            self.search.focus_handle(cx).is_focused(window) && window.last_input_was_keyboard();
        let filter = Button::new(self.key("filter"))
            .outline()
            .icon(Icon::new(AssetIcon::Filter))
            .label(if show == ShowApps::All {
                "Filter".to_string()
            } else {
                show.word().to_string()
            })
            .toggled(show != ShowApps::All)
            .dropdown_menu(move |mut menu, _, _| {
                for choice in [ShowApps::All, ShowApps::Connected, ShowApps::NotConnected] {
                    let entity = entity.clone();
                    menu = menu.item(
                        PopupMenuItem::new(choice.word())
                            .icon(Icon::new(choice.icon()))
                            .checked(show == choice)
                            .on_click(move |_, _, cx| {
                                _ = entity.update(cx, |this, cx| {
                                    this.show = choice;
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            });
        let grid = if cards.len() == 1 && shown.is_empty() || cards.is_empty() {
            v_flex()
                .items_center()
                .gap(px(12.))
                .py(px(48.))
                .px(px(16.))
                .rounded(px(12.))
                .bg(look::ink::wash(cx))
                .text_body()
                .text_color(look::ink::subtle(cx))
                .child(if searching {
                    format!("No apps match \u{201c}{}\u{201d}", query.trim())
                } else {
                    "No apps here yet".into()
                })
                .child(
                    Button::new(self.key("reset"))
                        .small()
                        .outline()
                        .label("Show all apps")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search.update(cx, |s, cx| s.set_value("", window, cx));
                            this.show = ShowApps::All;
                            this.set_view(ALL, cx);
                        })),
                )
                .into_any_element()
        } else {
            // The cards' own width: the page less the side list and its gap.
            let room = if side { width - 168. - 24. } else { width };
            let columns = if one_column {
                1
            } else if room >= THREE_COLUMNS {
                3
            } else {
                2
            };
            let mut rows = v_flex().gap(px(8.));
            let mut cards = cards.into_iter().peekable();
            while cards.peek().is_some() {
                let mut row = h_flex().items_stretch().gap(px(8.));
                for _ in 0..columns {
                    let cell = div().flex_1().min_w_0().flex().flex_col();
                    row = row.child(match cards.next() {
                        Some(card) => cell.child(card),
                        None => cell,
                    });
                }
                rows = rows.child(row);
            }
            rows.into_any_element()
        };
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before - now).abs() > 0.5 {
                    _ = ruler_entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let theme = cx.theme().clone();
        let nav = self.render_nav(side, cx);
        let content = v_flex()
            .flex_1()
            .min_w_0()
            .child(
                h_flex()
                    .mt(px(4.))
                    .mb(px(12.))
                    .gap(px(6.))
                    .items_baseline()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(heading),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(look::ink::subtle(cx))
                            .child(shown.len().to_string()),
                    ),
            )
            .child(grid);
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                // Escape clears the search first, then lets go of focus.
                if this.search.read(cx).value().is_empty() {
                    window.blur(cx);
                } else {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                }
                cx.notify();
                cx.stop_propagation();
            }))
            .role(Role::Group)
            .aria_label(self.title.clone())
            .relative()
            .w_full()
            .child(ruler)
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(self.title.clone()),
                            )
                            .when(self.subtitle.is_some() || self.learn_more.is_some(), |d| {
                                d.child(
                                    h_flex()
                                        .flex_wrap()
                                        .mt(px(4.))
                                        .gap(px(4.))
                                        .text_caption()
                                        .text_color(look::ink::muted(cx))
                                        .children(self.subtitle.clone())
                                        .children(self.learn_more.clone().map(|label| {
                                            h_flex()
                                                .id(self.key("learn"))
                                                .role(Role::Link)
                                                .aria_label(label.clone())
                                                .gap(px(2.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.info)
                                                .cursor_pointer()
                                                .hover(|s| s.underline())
                                                .on_click(cx.listener(|_, _, _, cx| {
                                                    cx.emit(AppDirectoryEvent::LearnMore)
                                                }))
                                                .child(label)
                                                .child(
                                                    Icon::new(AssetIcon::ArrowUpRight)
                                                        .size(px(12.))
                                                        .text_color(theme.info),
                                                )
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id(self.key("count"))
                            .test_support()
                            .role(Role::Status)
                            .aria_label(connected_line(&self.apps))
                            .flex_none()
                            .mt(px(6.))
                            .text_size(px(12.))
                            .line_height(px(20.))
                            .text_color(look::ink::subtle(cx))
                            .child(connected_line(&self.apps)),
                    ),
            )
            .child(
                h_flex()
                    .mt(px(20.))
                    .gap(px(8.))
                    .child(
                        // A grey well rather than an outlined box; a ring
                        // shows only when the keyboard brought focus here.
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(32.))
                            .px(px(4.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(if search_focused {
                                cx.theme().ring
                            } else {
                                cx.theme().transparent
                            })
                            .bg(look::ink::wash_strong(cx))
                            .child(
                                Input::new(&self.search).appearance(false).prefix(
                                    Icon::new(AssetIcon::Search)
                                        .size(px(14.))
                                        .text_color(look::ink::icon(cx)),
                                ),
                            ),
                    )
                    .child(filter),
            )
            .map(|d| {
                if side {
                    d.child(
                        h_flex()
                            .mt(px(24.))
                            .items_start()
                            .gap(px(24.))
                            .child(nav)
                            .child(content),
                    )
                } else {
                    d.child(div().mt(px(16.)).child(nav))
                        .child(div().mt(px(16.)).child(content))
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<DirectoryApp> {
        vec![
            DirectoryApp::new(
                "a",
                "Relay",
                "Relay Labs",
                "Alerts in your channels",
                "chat",
            )
            .essential(true)
            .state(ConnectState::On),
            DirectoryApp::new(
                "b",
                "Ledgerly",
                "Ledgerly",
                "Invoices and payouts",
                "billing",
            )
            .essential(true),
            DirectoryApp::new(
                "c",
                "Tally",
                "Tally Co",
                "Counts what visitors do",
                "analytics",
            ),
        ]
    }

    #[test]
    fn views_pick_their_apps() {
        let all = apps();
        let ids = |v: Vec<&DirectoryApp>| v.iter().map(|a| a.id.to_string()).collect::<Vec<_>>();
        assert_eq!(
            ids(in_view(&all, ESSENTIALS, "", ShowApps::All)),
            ["a", "b"]
        );
        assert_eq!(ids(in_view(&all, ALL, "", ShowApps::All)), ["a", "b", "c"]);
        assert_eq!(ids(in_view(&all, "analytics", "", ShowApps::All)), ["c"]);
        assert_eq!(ids(in_view(&all, ALL, "", ShowApps::Connected)), ["a"]);
        assert_eq!(
            ids(in_view(&all, ALL, "", ShowApps::NotConnected)),
            ["b", "c"]
        );
    }

    #[test]
    fn a_search_looks_across_every_category() {
        let all = apps();
        let found = in_view(&all, ESSENTIALS, "visitors", ShowApps::All);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id.as_ref(), "c");
        assert!(matches(&all[1], "LEDGER"));
        assert!(!matches(&all[1], "alerts"));
    }

    #[test]
    fn the_head_counts_connections() {
        let mut all = apps();
        assert_eq!(connected_line(&all), "1 connected");
        all[0].state = ConnectState::Off;
        assert_eq!(connected_line(&all), "None connected");
    }
}
