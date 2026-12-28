use super::*;

impl TestHandle {
    pub(super) fn new(content_size: Size<Pixels>) -> Self {
        Self {
            offset: Rc::new(Cell::new(Point::default())),
            content_size,
            drag_starts: Rc::new(Cell::new(0)),
            drag_ends: Rc::new(Cell::new(0)),
        }
    }
}

impl ScrollbarHandle for TestHandle {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        Bounds::new(Point::default(), size(px(100.), px(100.)))
    }

    fn offset(&self) -> Point<Pixels> {
        self.offset.get()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.offset.set(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        self.content_size
    }

    fn start_drag(&self) {
        self.drag_starts.set(self.drag_starts.get() + 1);
    }

    fn end_drag(&self) {
        self.drag_ends.set(self.drag_ends.get() + 1);
    }
}

impl Render for ScrollbarHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut scrollbar = Scrollbar::new(&self.handle).axis(self.axis).mode(self.mode);
        if let Some(size) = self.scroll_viewport_size {
            scrollbar = scrollbar.scroll_viewport_size(size);
        }

        div().relative().size(px(100.)).child(scrollbar)
    }
}

#[test]
fn layout_viewport_uses_current_element_bounds() {
    let expected = Bounds::new(point(px(20.), px(30.)), size(px(180.), px(12.)));
    let scrollbar =
        Scrollbar::horizontal(&TestHandle::new(size(px(600.), px(12.)))).viewport_from_layout();

    assert_eq!(scrollbar.resolved_viewport_bounds(expected), expected);
}

#[gpui::test]
fn instance_styles_override_theme_scrollbar_defaults(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let theme_track = gpui::hsla(0.1, 0.2, 0.3, 1.0);
        let theme_thumb = gpui::hsla(0.2, 0.3, 0.4, 1.0);
        let instance_thumb = gpui::hsla(0.3, 0.4, 0.5, 1.0);

        crate::Theme::global_mut(cx).scrollbar = crate::ScrollbarTheme::new()
            .with_mode(ScrollbarMode::Always)
            .with_motion(ScrollbarMotion::default())
            .with_styles(
                ScrollbarStyles::default()
                    .track(|style| style.width(px(13.)).bg(theme_track))
                    .thumb(|style| style.width(px(7.)).bg(theme_thumb)),
            );

        let scrollbar = Scrollbar::new(&TestHandle::new(Size::default()))
            .styles(|styles| styles.thumb(|style| style.bg(instance_thumb)));
        let (thumb, track, _, width, _, _, _) = scrollbar.style_for_normal(cx);

        assert_eq!(thumb, Background::from(instance_thumb));
        assert_eq!(track, theme_track);
        assert_eq!(width, px(7.));
        assert_eq!(cx.theme().scrollbar.styles().track.width, Some(px(13.)));
    });
}

impl Render for CoveredHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size(px(100.))
            .child(
                Scrollbar::new(&self.handle)
                    .axis(ScrollbarAxis::Vertical)
                    .mode(self.mode),
            )
            .child(
                div()
                    .absolute()
                    .left(self.cover.left())
                    .top(self.cover.top())
                    .w(self.cover.size.width)
                    .h(self.cover.size.height)
                    .occlude(),
            )
    }
}

#[gpui::test]
fn a_press_on_an_element_over_the_track_is_left_to_it(cx: &mut TestAppContext) {
    let cover = Bounds::new(point(px(50.), px(60.)), size(px(50.), px(40.)));
    let (cx, handle) = covered_harness(cx, ScrollbarMode::Always, cover);
    cx.simulate_click(point(px(95.), px(80.)), Modifiers::default());
    assert_eq!(handle.offset(), Point::default());

    // The track left uncovered still takes a press.
    cx.simulate_click(point(px(95.), px(50.)), Modifiers::default());
    assert!(handle.offset().y < px(0.));
}

#[gpui::test]
fn hovering_an_element_over_a_hover_scrollbar_does_not_reveal_it(cx: &mut TestAppContext) {
    let cover = Bounds::new(point(px(50.), px(0.)), size(px(50.), px(50.)));
    let (cx, handle) = covered_harness(cx, ScrollbarMode::Hover, cover);
    cx.simulate_mouse_move(point(px(95.), px(20.)), None, Modifiers::default());
    cx.run_until_parked();

    // Uncovered, but the bar never showed, so it takes no press.
    cx.simulate_click(point(px(95.), px(80.)), Modifiers::default());
    assert_eq!(handle.offset(), Point::default());
}

#[test]
fn full_track_thumb_does_not_reset_the_scroll_offset() {
    let geometry = ThumbGeometry::new(px(20.), px(40.), px(40.), px(500.), px(0.), px(4.), px(64.));
    let offset = point(px(0.), px(-100.));
    assert_eq!(
        geometry.drag_offset(
            Axis::Vertical,
            point(px(0.), px(50.)),
            point(px(0.), px(8.)),
            offset
        ),
        offset
    );
}

#[gpui::test]
fn repeated_touch_and_mouse_drags_keep_the_painted_grab_point(cx: &mut TestAppContext) {
    struct Probe {
        scrollbar: Scrollbar,
        painted: Rc<Cell<Bounds<Pixels>>>,
    }
    impl IntoElement for Probe {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for Probe {
        type RequestLayoutState = ();
        type PrepaintState = PrepaintState;
        fn id(&self) -> Option<ElementId> {
            Element::id(&self.scrollbar)
        }
        fn source_location(&self) -> Option<&'static Location<'static>> {
            None
        }
        fn request_layout(
            &mut self,
            id: Option<&GlobalElementId>,
            inspector: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            self.scrollbar.request_layout(id, inspector, window, cx)
        }
        fn prepaint(
            &mut self,
            id: Option<&GlobalElementId>,
            inspector: Option<&InspectorElementId>,
            bounds: Bounds<Pixels>,
            layout: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) -> PrepaintState {
            let state = self
                .scrollbar
                .prepaint(id, inspector, bounds, layout, window, cx);
            self.painted.set(state.states[0].thumb_fill_bounds);
            state
        }
        fn paint(
            &mut self,
            id: Option<&GlobalElementId>,
            inspector: Option<&InspectorElementId>,
            bounds: Bounds<Pixels>,
            layout: &mut (),
            state: &mut PrepaintState,
            window: &mut Window,
            cx: &mut App,
        ) {
            self.scrollbar
                .paint(id, inspector, bounds, layout, state, window, cx);
        }
    }
    struct Root {
        handle: TestHandle,
        painted: Rc<Cell<Bounds<Pixels>>>,
        axis: ScrollbarAxis,
        viewport: Bounds<Pixels>,
    }
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size(px(400.)).child(Probe {
                scrollbar: Scrollbar::new(&self.handle)
                    .axis(self.axis)
                    .mode(ScrollbarMode::Always)
                    .viewport_bounds(self.viewport)
                    .styles(|style| {
                        style
                            .thumb(|style| style.inset(px(6.)).min_length(px(64.)))
                            .thumb_active(|style| style.inset(px(3.)).min_length(px(72.)))
                    }),
                painted: self.painted.clone(),
            })
        }
    }
    for touch in [true, false] {
        for vertical in [true, false] {
            for (origin, viewport_size, content_size) in [
                (Point::default(), 200., 1000.),
                (point(px(30.), px(40.)), 240., 500.),
            ] {
                let handle = TestHandle::new(size(px(content_size), px(content_size)));
                handle.set_offset(point(px(-100.), px(-100.)));
                let painted = Rc::new(Cell::new(Bounds::default()));
                let (_, cx) = cx.add_window_view({
                    let handle = handle.clone();
                    let painted = painted.clone();
                    move |_, _| Root {
                        handle,
                        painted,
                        axis: if vertical {
                            ScrollbarAxis::Vertical
                        } else {
                            ScrollbarAxis::Both
                        },
                        viewport: Bounds::new(origin, size(px(viewport_size), px(viewport_size))),
                    }
                });
                cx.update(|window, cx| window.draw(cx).clear(cx));
                let initial = painted.get();
                let start = initial.center();
                let grab = if vertical {
                    start.y - initial.origin.y
                } else {
                    start.x - initial.origin.x
                };
                let axis_delta = |value| {
                    if vertical {
                        point(px(0.), px(value))
                    } else {
                        point(px(value), px(0.))
                    }
                };
                let axis_value = |point: Point<Pixels>| if vertical { point.y } else { point.x };
                let started_position = if touch { start + axis_delta(5.) } else { start };
                if touch {
                    cx.simulate_event(TouchDragEvent {
                        phase: TouchPhase::Started,
                        start_position: start,
                        position: started_position,
                    });
                } else {
                    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
                }
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(
                    (axis_value(painted.get().origin) + grab - axis_value(started_position)).abs()
                        < px(0.1),
                    "starting must preserve the grab point and first displacement"
                );
                let mut reference_offset = px(0.);
                let mut offset_per_pixel = 0.;
                for delta in [0., 24., -8., 32., -10., 8., 0.] {
                    let position = start + axis_delta(delta);
                    if touch {
                        cx.simulate_event(TouchDragEvent {
                            phase: TouchPhase::Moved,
                            start_position: start,
                            position,
                        });
                    } else {
                        cx.simulate_mouse_move(
                            position,
                            Some(MouseButton::Left),
                            Modifiers::default(),
                        );
                    }
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    if delta == 0. {
                        reference_offset = axis_value(handle.offset());
                    }
                    if delta == 24. {
                        offset_per_pixel =
                            (axis_value(handle.offset()) - reference_offset) / px(24.);
                    }
                    let actual = if vertical {
                        painted.get().origin.y + grab
                    } else {
                        painted.get().origin.x + grab
                    };
                    let expected = if vertical { position.y } else { position.x };
                    assert!(
                        (actual - expected).abs() < px(0.1),
                        "touch={touch} vertical={vertical} delta={delta}: painted grab {actual:?}, pointer {expected:?}"
                    );
                }
                // Release contains a final displacement without an intervening move.
                let expected_offset = reference_offset + px(12.) * offset_per_pixel;
                if touch {
                    cx.simulate_event(TouchDragEvent {
                        phase: TouchPhase::Ended,
                        start_position: start,
                        position: start + axis_delta(12.),
                    });
                } else {
                    cx.simulate_mouse_up(
                        start + axis_delta(12.),
                        MouseButton::Left,
                        Modifiers::default(),
                    );
                }
                assert!(
                    (axis_value(handle.offset()) - expected_offset).abs() < px(0.1),
                    "release must flush the last displacement"
                );
                let released_offset = handle.offset();
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert_eq!(
                    handle.offset(),
                    released_offset,
                    "leaving active styling must not scroll"
                );
            }
        }
    }
}
