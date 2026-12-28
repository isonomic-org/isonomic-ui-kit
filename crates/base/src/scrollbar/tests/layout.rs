use super::*;

#[gpui::test]
fn track_width_follows_the_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        assert_eq!(Scrollbar::track_width(cx), Scrollbar::width());
        crate::Theme::global_mut(cx).scrollbar = crate::ScrollbarTheme::new()
            .with_styles(ScrollbarStyles::default().track(|track| track.width(px(10.))));
        assert_eq!(Scrollbar::track_width(cx), px(10.));
    });
}

#[test]
fn thumb_radius_is_limited_by_its_actual_bounds() {
    let vertical_thumb = Bounds::new(Point::default(), size(px(8.), px(80.)));
    let horizontal_thumb = Bounds::new(Point::default(), size(px(80.), px(6.)));

    assert_eq!(clamp_thumb_radius(px(6.), vertical_thumb), px(4.));
    assert_eq!(clamp_thumb_radius(px(6.), horizontal_thumb), px(3.));
    assert_eq!(
        clamp_thumb_radius(Pixels::ZERO, vertical_thumb),
        Pixels::ZERO
    );
}

#[test]
fn visibility_animation_uses_direction_specific_curves_and_durations() {
    let start = Instant::now();
    let mut animation = VisibilityAnimation::hidden(start);

    animation.set_visible(true, ScrollbarEntrance::SlideAndFade, ENTER, EXIT, start);
    assert_eq!(animation.sample(start).opacity, 0.0);
    let entering = animation.sample(start + ENTER / 2).position;
    assert!(entering > 0.5, "ease-out must advance quickly");
    let entered = animation.sample(start + ENTER);
    assert_eq!(entered.opacity, 1.0);
    assert_eq!(entered.position, 1.0);

    animation.set_visible(
        false,
        ScrollbarEntrance::SlideAndFade,
        ENTER,
        EXIT,
        start + ENTER,
    );
    let exiting = animation.sample(start + ENTER + EXIT / 2).opacity;
    assert!(exiting > 0.5, "ease-in must remain visible early in exit");
    assert_eq!(animation.sample(start + ENTER + EXIT).opacity, 0.0);
}

#[test]
fn entrance_fades_linearly_while_position_eases_out() {
    let start = Instant::now();
    let mut animation = VisibilityAnimation::hidden(start);
    animation.set_visible(true, ScrollbarEntrance::SlideAndFade, ENTER, EXIT, start);

    let halfway = animation.sample(start + ENTER / 2);
    assert!((halfway.opacity - 0.5).abs() < 0.001);
    assert!(halfway.position > halfway.opacity);
}

#[test]
fn fade_entrance_snaps_position_and_animates_opacity() {
    let start = Instant::now();
    let mut animation = VisibilityAnimation::hidden(start);
    animation.set_visible(true, ScrollbarEntrance::Fade, ENTER, EXIT, start);

    let initial = animation.sample(start);
    assert_eq!(initial.opacity, 0.0);
    assert_eq!(initial.position, 1.0);
    let halfway = animation.sample(start + ENTER / 2);
    assert!((halfway.opacity - 0.5).abs() < 0.001);
    assert_eq!(halfway.position, 1.0);
}

#[test]
fn active_visibility_adopts_a_changed_entrance_policy() {
    let start = Instant::now();
    let halfway = start + ENTER / 2;
    let mut animation = VisibilityAnimation::hidden(start);
    animation.set_visible(true, ScrollbarEntrance::SlideAndFade, ENTER, EXIT, start);
    let before = animation.sample(halfway);

    animation.set_visible(true, ScrollbarEntrance::Fade, ENTER, EXIT, halfway);
    let after = animation.sample(halfway);

    assert_eq!(
        after.opacity, before.opacity,
        "policy changes must not flash"
    );
    assert_eq!(after.position, 1.0, "fade entrance must stop stale sliding");
}

#[test]
fn base_ships_no_motion_of_its_own() {
    let motion = ScrollbarMotion::default();
    assert_eq!(motion.enter(), Duration::ZERO);
    assert_eq!(motion.exit(), Duration::ZERO);
    assert_eq!(motion.expand(), Duration::ZERO);
    assert_eq!(motion.entrance(), ScrollbarEntrance::Fade);
    assert_eq!(motion.thumb_hover_entrance(), ScrollbarEntrance::Fade);
    assert_eq!(
        motion.idle(),
        DEFAULT_IDLE,
        "the visibility hold is behavior, not motion, and must stay usable"
    );
}

#[test]
fn motionless_base_snaps_every_transition() {
    let now = Instant::now();
    let motion = ScrollbarMotion::default();
    let mut visibility = VisibilityAnimation::hidden(now);

    visibility.set_visible(true, motion.entrance(), motion.enter(), motion.exit(), now);
    let shown = visibility.sample(now);
    assert_eq!(shown.opacity, 1.0);
    assert_eq!(shown.position, 1.0);
    assert!(!shown.running, "a motionless theme must request no frames");
    assert_eq!(
        visibility_translation(Axis::Vertical, px(16.), shown.position),
        Point::default()
    );

    visibility.set_visible(false, motion.entrance(), motion.enter(), motion.exit(), now);
    let hidden = visibility.sample(now);
    assert_eq!(hidden.opacity, 0.0);
    assert_eq!(hidden.position, 0.0);
    assert!(!hidden.running);

    let mut width = WidthAnimation::new(now);
    assert_eq!(
        width.set_target(px(8.), motion.expand(), now),
        (px(8.), false)
    );
}

#[test]
fn a_zero_duration_settles_a_transition_already_in_flight() {
    let start = Instant::now();
    let mut animation = VisibilityAnimation::hidden(start);
    animation.set_visible(true, ScrollbarEntrance::SlideAndFade, ENTER, EXIT, start);

    // Reduced motion turns on midway through the entrance.
    let midway = start + ENTER / 2;
    animation.set_visible(
        true,
        ScrollbarEntrance::SlideAndFade,
        Duration::ZERO,
        Duration::ZERO,
        midway,
    );
    let settled = animation.sample(midway);
    assert_eq!(settled.opacity, 1.0);
    assert_eq!(settled.position, 1.0);
    assert!(!settled.running);
}

#[test]
fn thumb_expansion_animates_in_both_directions() {
    let start = Instant::now();
    let mut animation = WidthAnimation::new(start);
    assert_eq!(animation.set_target(px(6.), EXPAND, start), (px(6.), false));

    let (initial, running) = animation.set_target(px(8.), EXPAND, start);
    assert_eq!(initial, px(6.));
    assert!(running);
    let (expanded_halfway, _) = animation.sample(start + EXPAND / 2);
    assert!(expanded_halfway > px(7.));

    let reversal = start + EXPAND / 2;
    let before = animation.sample(reversal).0;
    let (after_reversal, running) = animation.set_target(px(6.), EXPAND, reversal);
    assert_eq!(after_reversal, before);
    assert!(running);
    assert_eq!(animation.sample(reversal + EXPAND).0, px(6.));
}

#[test]
fn reduced_motion_snaps_thumb_expansion() {
    let now = Instant::now();
    let mut animation = WidthAnimation::new(now);
    assert_eq!(
        animation.set_target(px(8.), Duration::ZERO, now),
        (px(8.), false)
    );
}

#[test]
fn visibility_animation_reverses_from_current_progress() {
    let start = Instant::now();
    let mut animation = VisibilityAnimation::hidden(start);
    animation.set_visible(true, ScrollbarEntrance::SlideAndFade, ENTER, EXIT, start);
    let reversal_time = start + Duration::from_millis(60);
    let before = animation.sample(reversal_time);

    animation.set_visible(
        false,
        ScrollbarEntrance::SlideAndFade,
        ENTER,
        EXIT,
        reversal_time,
    );
    let reversed = animation.sample(reversal_time);
    assert_eq!(reversed.opacity, before.opacity);
    assert_eq!(reversed.position, before.position);
    let after = animation.sample(reversal_time + Duration::from_millis(10));
    assert!(after.opacity < before.opacity);
    assert!(after.position < before.position);
}

#[test]
fn idle_boundary_starts_the_exit_without_a_jump() {
    let activity = Instant::now();
    let exit_start = activity + DEFAULT_IDLE;
    let mut animation = VisibilityAnimation::hidden(activity - ENTER);
    animation.set_visible(true, ScrollbarEntrance::Fade, ENTER, EXIT, activity - ENTER);
    assert!(!wants_visible(
        ScrollbarMode::Scrolling,
        false,
        false,
        Some(activity),
        DEFAULT_IDLE,
        exit_start,
    ));

    animation.set_visible(false, ScrollbarEntrance::Fade, ENTER, EXIT, exit_start);
    let start = animation.sample(exit_start);
    assert_eq!(start.opacity, 1.0);
    assert_eq!(start.position, 1.0);
    assert_eq!(animation.sample(exit_start + EXIT).opacity, 0.0);
}

#[test]
fn typed_styles_are_fluent_and_include_geometry() {
    let track = gpui::hsla(0.1, 0.2, 0.3, 1.0);
    let border = gpui::hsla(0.2, 0.3, 0.4, 1.0);
    let thumb = gpui::hsla(0.3, 0.4, 0.5, 1.0);
    let hover = gpui::hsla(0.4, 0.5, 0.6, 1.0);
    let active = gpui::hsla(0.5, 0.6, 0.7, 1.0);
    let scrollbar = Scrollbar::new(&TestHandle::new(Size::default())).styles(|styles| {
        styles
            .track(|style| {
                style
                    .width(px(14.))
                    .bg(track)
                    .border_color(border)
                    .when(false, |style| style.width(px(99.)))
            })
            .thumb(|style| {
                style
                    .width(px(7.))
                    .inset(px(3.))
                    .radius(px(3.5))
                    .min_length(px(40.))
                    .bg(thumb)
            })
            .thumb_hover(|style| style.width(px(9.)).bg(hover))
            .thumb_active(|style| style.radius(px(4.5)).bg(active))
    });

    assert_eq!(scrollbar.styles.track.background, Some(track));
    assert_eq!(scrollbar.styles.track.border, Some(border));
    assert_eq!(scrollbar.styles.track.width, Some(px(14.)));
    assert!(scrollbar.styles.thumb.background.is_some());
    assert_eq!(scrollbar.styles.thumb.width, Some(px(7.)));
    assert_eq!(scrollbar.styles.thumb.inset, Some(px(3.)));
    assert_eq!(scrollbar.styles.thumb.radius, Some(px(3.5)));
    assert_eq!(scrollbar.styles.thumb.min_length, Some(px(40.)));
    assert!(scrollbar.styles.thumb_hover.background.is_some());
    assert_eq!(scrollbar.styles.thumb_hover.width, Some(px(9.)));
    assert!(scrollbar.styles.thumb_active.background.is_some());
    assert_eq!(scrollbar.styles.thumb_active.radius, Some(px(4.5)));
}

#[gpui::test]
fn unstyled_thumb_follows_the_theme_rather_than_a_fixed_colour(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let scrollbar = Scrollbar::new(&TestHandle::new(Size::default()));

        let light = gpui::hsla(0., 0., 0.04, 1.0);
        crate::Theme::global_mut(cx).tokens.colors.foreground = light;
        let (on_light, ..) = scrollbar.style_for_normal(cx);

        let dark = gpui::hsla(0., 0., 0.98, 1.0);
        crate::Theme::global_mut(cx).tokens.colors.foreground = dark;
        let (on_dark, ..) = scrollbar.style_for_normal(cx);

        assert_eq!(on_light, Background::from(light.alpha(0.35)));
        assert_eq!(on_dark, Background::from(dark.alpha(0.35)));
        // The point of the change: a thumb that never moved with the
        // palette was invisible on one of the two surfaces.
        assert_ne!(on_light, on_dark);
    });
}

#[gpui::test]
fn a_styled_thumb_still_beats_the_theme_derived_default(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let chosen = gpui::hsla(0.6, 0.5, 0.5, 1.0);
        crate::Theme::global_mut(cx).tokens.colors.foreground = gpui::hsla(0., 0., 0.98, 1.0);

        let scrollbar = Scrollbar::new(&TestHandle::new(Size::default()))
            .styles(|styles| styles.thumb(|style| style.bg(chosen)));
        let (thumb, ..) = scrollbar.style_for_normal(cx);

        assert_eq!(thumb, Background::from(chosen));
    });
}

#[gpui::test]
fn auto_hide_modes_use_a_six_pixel_resting_thumb(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let handle = TestHandle::new(Size::default());
        let scrolling = Scrollbar::new(&handle).mode(ScrollbarMode::Scrolling);
        let always = Scrollbar::new(&handle).mode(ScrollbarMode::Always);

        assert_eq!(scrolling.style_for_normal(cx).3, px(6.));
        assert_eq!(always.style_for_normal(cx).3, px(6.));
    });
}

#[gpui::test]
fn no_overflow_has_no_interactive_track(cx: &mut TestAppContext) {
    let (cx, handle) = harness(
        cx,
        ScrollbarAxis::Both,
        ScrollbarMode::Always,
        size(px(100.), px(100.)),
    );
    cx.simulate_click(point(px(95.), px(80.)), Modifiers::default());
    assert_eq!(handle.offset(), Point::default());
}

#[test]
fn thumb_geometry_maps_content_viewport_to_padded_track() {
    let geometry = ThumbGeometry::new(px(20.), px(96.), px(80.), px(160.), px(0.), px(0.), px(0.));

    assert_eq!(geometry.length, px(48.));
    assert_eq!(geometry.travel, px(48.));
    assert_eq!(geometry.extent, px(80.));
    assert_eq!(geometry.offset(px(68.), px(0.)), px(-80.));

    let barely_overflowing =
        ThumbGeometry::new(px(20.), px(96.), px(80.), px(85.), px(0.), px(0.), px(0.));
    assert_eq!(barely_overflowing.extent, px(5.));
    assert!(barely_overflowing.travel > px(0.));
    assert_eq!(
        barely_overflowing.offset(px(20.) + barely_overflowing.travel, px(0.)),
        px(-5.)
    );
}
