use super::*;

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let child_clicks = self.child_clicks.clone();
        let group_clicks = self.group_clicks.clone();
        TabBar::new("tabs")
            .w(px(240.))
            .child(
                Tab::new()
                    .debug_selector(|| "first-tab".into())
                    .disabled(self.disabled)
                    .label("First")
                    .on_click(move |_, _, _| child_clicks.set(child_clicks.get() + 1)),
            )
            .when(self.group_handler, |tabs| {
                tabs.on_click(move |ix, _, _| group_clicks.set(*ix + 1))
            })
    }
}

impl Render for WindowTabs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected.clone();
        let closed = self.closed.clone();
        TabBar::new("window-tabs")
            .window()
            .w(px(480.))
            .selected_index(0)
            .on_click(move |ix, _, _| selected.set(Some(*ix)))
            .on_close(move |ix, _, _| closed.borrow_mut().push(*ix))
            .children((0..3).map(|ix| {
                Tab::new()
                    .label(format!("Tab {ix}"))
                    .debug_selector(move || format!("window-tab-{ix}"))
            }))
    }
}

impl Render for MenuHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let events = self.events.clone();
        let tab = |label: &'static str, clicks: Rc<RefCell<Vec<String>>>| {
            let events = events.clone();
            Tab::new()
                .debug_selector(move || format!("{label}-tab"))
                .label(label)
                .on_click(move |event, _, _| {
                    clicks.borrow_mut().push(format!("tab {label}"));
                    events.borrow_mut().push(event.clone());
                })
        };
        let clicks = self.clicks.clone();
        div().size_full().child(
            TabBar::new("menu-tabs")
                .w(px(240.))
                .menu(true)
                .child(tab("First", self.clicks.clone()))
                .child(tab("Second", self.clicks.clone()))
                .when(self.group_handler, |tabs| {
                    tabs.on_click(move |ix, _, _| clicks.borrow_mut().push(format!("bar {ix}")))
                }),
        )
    }
}

impl Render for ContentHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TabBar::new("content-tabs").w(px(320.)).child(
            Tab::new()
                .prefix(div().debug_selector(|| "tab-prefix".into()).child("P"))
                .child(div().debug_selector(|| "tab-child".into()).child("Content"))
                .suffix(div().debug_selector(|| "tab-suffix".into()).child("S")),
        )
    }
}

impl Render for DirectionHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TabBar::new("direction-tabs")
            .w(px(400.))
            .child(Tab::new().child(div().debug_selector(|| "rtl-tab-0".into()).child("A")))
            .child(Tab::new().child(div().debug_selector(|| "rtl-tab-1".into()).child("B")))
            .when(self.suffix, |this| {
                this.suffix(div().debug_selector(|| "rtl-suffix".into()).child("S"))
            })
    }
}

impl ScrollHarness {
    pub(super) fn tabs() -> impl Iterator<Item = Tab> {
        (0..5).map(|ix| {
            Tab::new()
                .w(px(60.))
                .label(format!("Tab {ix}"))
                .debug_selector(move || format!("tab-{ix}"))
        })
    }
}

impl Render for ScrollHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(100.)).child(
            TabBar::new("scrolling-tabs")
                .w_full()
                .segmented()
                .menu(true)
                .track_scroll(&self.scroll_handle)
                .selected_index(4)
                .children(Self::tabs()),
        )
    }
}

impl DynamicScrollHarness {
    pub(super) fn tabs(&self) -> impl Iterator<Item = Tab> {
        (0..self.tabs).map(|ix| {
            Tab::new()
                .w(px(60.))
                .label(format!("Tab {ix}"))
                .debug_selector(move || format!("dynamic-tab-{ix}"))
        })
    }
}

impl Render for DynamicScrollHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(100.))
            .debug_selector(|| "dynamic-bar".into())
            .child(
                TabBar::new("dynamic-scrolling-tabs")
                    .with_size(self.size)
                    .w_full()
                    .segmented()
                    .menu(self.menu)
                    .track_scroll(&self.scroll_handle)
                    .selected_index(self.selected_index)
                    .children(self.tabs()),
            )
    }
}

impl ManualScrollHarness {
    pub(super) fn tabs(&self) -> impl Iterator<Item = Tab> {
        let width = if self.label == "old" {
            px(60.)
        } else {
            px(120.)
        };
        let label = self.label;
        (0..self.tabs).map(move |ix| {
            Tab::new()
                .w(width)
                .label(format!("Tab {ix} {label}"))
                .debug_selector(move || format!("manual-tab-{ix}"))
        })
    }
}

impl Render for ManualScrollHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(160.)).h(px(40.)).child(
            div().relative().top(self.top).w_full().child(
                TabBar::new("manual-scrolling-tabs")
                    .w_full()
                    .segmented()
                    .menu(true)
                    .track_scroll(&self.scroll_handle)
                    .selected_index(self.selected_index)
                    .children(self.tabs()),
            ),
        )
    }
}

impl Render for FlexHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.))
            .debug_selector(|| "flex-bar".into())
            .child(
                TabBar::new("flex-tabs")
                    .w_full()
                    .with_variant(self.variant)
                    .selected_index(0)
                    .child(
                        Tab::new()
                            .flex_1()
                            .label("A")
                            .debug_selector(|| "flex-tab-0".into()),
                    )
                    .child(
                        Tab::new()
                            .flex_1()
                            .label("B")
                            .debug_selector(|| "flex-tab-1".into()),
                    ),
            )
    }
}

impl Render for ClickRevealHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Neither callback notifies.
        div()
            .w(px(100.))
            .debug_selector(|| "click-bar".into())
            .child(
                TabBar::new("click-reveal-tabs")
                    .w_full()
                    .when_some(self.scroll_handle.as_ref(), |tabs, handle| {
                        tabs.track_scroll(handle)
                    })
                    .children((0..5).map(|ix| {
                        Tab::new()
                            .w(px(60.))
                            .label(format!("Tab {ix}"))
                            .debug_selector(move || format!("click-tab-{ix}"))
                            .on_click(|_, _, _| {})
                    }))
                    .when(self.group_handler, |tabs| tabs.on_click(|_, _, _| {})),
            )
    }
}

impl Render for WheelHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .debug_selector(|| "wheel-bar".into())
            .child(wheel_tabs(self.scroll_handle.as_ref(), self.variant, 6))
    }
}

impl WheelParent {
    pub(super) fn offset(&self) -> Option<(usize, Pixels)> {
        match self {
            Self::Div(handle) => Some((0, -handle.offset().y)),
            Self::List(state) => {
                let offset = state.logical_scroll_top();
                Some((offset.item_ix, offset.offset_in_item))
            }
            // Component Scrollable keeps its viewport handle private. Its
            // actual movement is checked through the tab's rendered Y bound.
            Self::Scrollable => None,
        }
    }
}

impl Render for NestedWheelHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.parent {
            WheelParent::Div(parent) => crate::v_flex()
                .id("wheel-parent")
                .w(px(160.))
                .h(px(100.))
                .overflow_y_scroll()
                .lock_scroll_axis()
                .track_scroll(parent)
                .child(div().w_full().h(px(60.)).flex_shrink_0().child(wheel_tabs(
                    Some(&self.scroll_handle),
                    TabVariant::Tab,
                    self.tabs,
                )))
                .child(div().h(px(400.)).flex_shrink_0())
                .into_any_element(),
            WheelParent::Scrollable => crate::v_flex()
                .w(px(160.))
                .h(px(100.))
                .child(div().w_full().h(px(60.)).flex_shrink_0().child(wheel_tabs(
                    Some(&self.scroll_handle),
                    TabVariant::Tab,
                    self.tabs,
                )))
                .child(div().h(px(400.)).flex_shrink_0())
                .overflow_y_scrollbar()
                .into_any_element(),
            WheelParent::List(parent) => {
                let handle = self.scroll_handle.clone();
                let tabs = self.tabs;
                div()
                    .w(px(160.))
                    .h(px(100.))
                    .child(
                        gpui::list(parent.clone(), move |ix, _, _| {
                            if ix == 0 {
                                div()
                                    .w_full()
                                    .h(px(60.))
                                    .child(wheel_tabs(Some(&handle), TabVariant::Tab, tabs))
                                    .into_any_element()
                            } else {
                                div().w_full().h(px(40.)).into_any_element()
                            }
                        })
                        .w_full()
                        .h_full(),
                    )
                    .into_any_element()
            }
        }
    }
}

impl Render for WheelLineHeightHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The scroll viewport inherits these values. Tab's own label styling
        // is below that viewport and must not determine its wheel distance.
        div()
            .w(px(160.))
            .h(px(64.))
            .text_size(self.font_size)
            .line_height(self.line_height)
            .child(wheel_tabs(Some(&self.scroll_handle), TabVariant::Tab, 6))
    }
}

impl Render for WheelHitboxHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .w(px(240.))
            .h(px(64.))
            .child(
                wheel_tabs(Some(&self.scroll_handle), TabVariant::Tab, 6)
                    .prefix(
                        div()
                            .w(px(40.))
                            .h(px(32.))
                            .debug_selector(|| "wheel-prefix".into())
                            .child("P"),
                    )
                    .suffix(
                        div()
                            .w(px(40.))
                            .h(px(32.))
                            .debug_selector(|| "wheel-suffix".into())
                            .child("S"),
                    ),
            )
            .when(self.occluded, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .debug_selector(|| "wheel-occluder".into()),
                )
            })
    }
}

impl Render for LateBar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(self.width)
            .overflow_hidden()
            .when(self.shown, |this| {
                this.child(
                    TabBar::new("late-tabs")
                        .underline()
                        .selected_index(0)
                        .child(Tab::new().label("First"))
                        .child(Tab::new().label("Second")),
                )
            })
    }
}

impl Render for DisabledSegments {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TabBar::new("disabled-segments")
            .segmented()
            .selected_index(0)
            .child(Tab::new().label("Keep").disabled(true))
            .child(Tab::new().label("Delete").disabled(true))
    }
}
