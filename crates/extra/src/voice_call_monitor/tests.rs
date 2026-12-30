use super::*;
use isonomic_ui::{AppContext as _, Entity, TestAppContext};

fn lat(model: u32) -> VoiceLatency {
    VoiceLatency {
        endpoint: 180,
        transcribe: 70,
        model,
        voice: 120,
        network: 45,
    }
}

#[test]
fn answer_times_add_up_and_take_a_median() {
    assert_eq!(lat(210).total(), 625);
    let turns = vec![
        VoiceTurn::person("1", "Hi"),
        VoiceTurn::agent("2", "Hello").response(lat(210)),
        VoiceTurn::person("3", "Refund?"),
        VoiceTurn::agent("4", "Sure").response(lat(645)),
        VoiceTurn::agent("5", "Done").response(lat(300)),
    ];
    assert_eq!(p50(&turns), Some(715));
    assert_eq!(p50(&turns[..2]), Some(625));
    assert_eq!(p50(&[]), None);
    assert_eq!(exchange(&turns).len(), 2);
    assert_eq!(exchange(&turns)[0].id().as_ref(), "4");
}

#[test]
fn times_read_against_the_budget() {
    assert_eq!(against(625, 800), ("175 ms under".into(), false));
    assert_eq!(against(1060, 800), ("260 ms over".into(), true));
    assert_eq!(ms(1060), "1,060 ms");
    assert_eq!(call_time(125), "02:05");
    assert_eq!(share(210, 625), "34%");
    assert_eq!(
        spoken_pause(&lat(645), 800),
        "The agent took 1,060 ms, 260 ms over; most of it in model"
    );
}

#[test]
fn the_live_pause_label_stays_on_the_track() {
    assert_eq!(live_label_x(80., 200.), Some(80.));
    assert_eq!(live_label_x(10., 200.), Some(30.));
    assert_eq!(live_label_x(250., 200.), Some(200.));
    assert_eq!(live_label_x(15., 30.), Some(30.));
    // Before the track is measured it is 0 wide, and a narrow monitor
    // leaves it under 30: no room for the label.
    assert_eq!(live_label_x(0., 0.), None);
    assert_eq!(live_label_x(12., 24.), None);
}

/// A monitor `width` wide whose agent is thinking.
struct Narrow(Entity<VoiceCallMonitor>, f32);

impl Render for Narrow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(self.1)).h(px(400.)).child(self.0.clone())
    }
}

/// The first frames of a thinking agent: the track is 0 wide on the
/// first, and stays under 30 in a monitor that narrow.
#[isonomic_ui::test]
fn a_thinking_agent_draws_before_the_track_is_wide_enough(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    for width in [0., 60., 90., 400.] {
        let (_, cx) = cx.add_window_view(|_, cx| {
            let monitor = cx.new(|cx| {
                let mut monitor = VoiceCallMonitor::new("agent", "Agent", cx)
                    .status(VoiceStatus::Listening)
                    .turns(vec![VoiceTurn::person("1", "Hi")]);
                monitor.set_status(VoiceStatus::Thinking, cx);
                monitor
            });
            Narrow(monitor, width)
        });
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
}

#[test]
fn unsaid_words_start_after_the_spoken_ones() {
    assert_eq!(unsaid("one two  three", 2), Some(9..14));
    assert_eq!(unsaid("one two", 2), None);
    assert_eq!(unsaid("one two", 0), Some(0..7));
}

struct LiveCall(Entity<VoiceCallMonitor>, FocusHandle);

impl Render for LiveCall {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w(px(400.))
            .child(self.0.clone())
            .child(div().id("other").track_focus(&self.1).child("Other"))
    }
}

fn live_call(
    cx: &mut TestAppContext,
) -> (
    Entity<VoiceCallMonitor>,
    FocusHandle,
    &mut isonomic_ui::VisualTestContext,
) {
    cx.update(isonomic_ui::init);
    let (page, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        let call = cx.new(|cx| {
            let mut call = VoiceCallMonitor::new("agent", "Agent", cx)
                .turns(vec![VoiceTurn::agent("1", "Hello").response(lat(210))]);
            call.set_status(VoiceStatus::Speaking, cx);
            call
        });
        LiveCall(call, cx.focus_handle())
    });
    // Measure the track, then draw the completed pause.
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let (call, other) = page.read_with(cx, |page, _| (page.0.clone(), page.1.clone()));
    (call, other, cx)
}

#[isonomic_ui::test]
fn replacing_a_focused_pause_moves_focus_to_pause_button(cx: &mut TestAppContext) {
    let (call, _, cx) = live_call(cx);
    cx.update(|window, cx| {
        call.read(cx).pauses[0].focus.clone().focus(window, cx);
        window.draw(cx).clear(cx);
    });
    call.update(cx, |call, cx| {
        call.set_status(VoiceStatus::Listening, cx);
        call.set_turns(vec![VoiceTurn::agent("2", "Hi").response(lat(100))], cx);
        call.set_status(VoiceStatus::Speaking, cx);
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(call.read(cx).pause_button.is_focused(window));
    });
}

#[isonomic_ui::test]
fn latency_focus_survives_updates_and_moves_on_reset(cx: &mut TestAppContext) {
    let (call, _, cx) = live_call(cx);
    let part = call.read_with(cx, |call, _| call.part_focus[2].clone());
    cx.update(|window, cx| part.focus(window, cx));
    call.update(cx, |call, cx| {
        call.set_turns(vec![VoiceTurn::agent("2", "Hi").response(lat(100))], cx);
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(part.is_focused(window));
    });
    call.update(cx, |call, cx| call.set_turns(Vec::new(), cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(call.read(cx).pause_button.is_focused(window));
    });
}

#[isonomic_ui::test]
fn resetting_the_call_leaves_another_control_focused(cx: &mut TestAppContext) {
    let (call, other, cx) = live_call(cx);
    cx.update(|window, cx| other.focus(window, cx));
    call.update(cx, |call, cx| call.set_turns(Vec::new(), cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(other.is_focused(window));
    });
}

#[isonomic_ui::test]
fn evicting_a_focused_pause_before_render_keeps_focus_in_the_call(cx: &mut TestAppContext) {
    let (call, _, cx) = live_call(cx);
    cx.update(|window, cx| {
        call.read(cx).pauses[0].focus.clone().focus(window, cx);
        window.draw(cx).clear(cx);
    });
    call.update(cx, |call, cx| {
        for _ in 0..400 {
            call.push((0., 0.));
        }
        assert!(call.pauses.is_empty());
        cx.notify();
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(call.read(cx).pause_button.is_focused(window));
    });
}

#[isonomic_ui::test]
fn removing_the_last_detail_after_hangup_focuses_the_monitor(cx: &mut TestAppContext) {
    let (call, _, cx) = live_call(cx);
    let part = call.read_with(cx, |call, _| call.part_focus[0].clone());
    cx.update(|window, cx| part.focus(window, cx));
    call.update(cx, |call, cx| {
        call.set_status(VoiceStatus::Ended, cx);
        call.set_turns(Vec::new(), cx);
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(call.read(cx).focus.is_focused(window));
    });
}
