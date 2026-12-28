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
