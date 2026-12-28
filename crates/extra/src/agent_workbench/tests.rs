use super::*;

fn run() -> Vec<WorkbenchStep> {
    vec![
        WorkbenchStep::new("a", "Reading the brief").at(StepAt::Files),
        WorkbenchStep::new("b", "Checking the calendar").tool("calendar"),
        WorkbenchStep::new("c", "Writing the reply")
            .tool("mail")
            .running(true),
    ]
}

#[test]
fn tools_say_how_they_stand() {
    let steps = run();
    assert_eq!(tool_state(&steps, false, "mail"), ToolState::Calling);
    assert_eq!(tool_state(&steps, false, "calendar"), ToolState::Used);
    assert_eq!(tool_state(&steps, false, "drive"), ToolState::Ready);
    // Once finished nothing is called any more.
    assert_eq!(tool_state(&steps, true, "mail"), ToolState::Used);
    assert_eq!(agent_state(&steps, false), "Working");
    assert_eq!(agent_state(&steps, true), "Done");
    assert_eq!(agent_state(&[], false), "Ready");
}

#[test]
fn the_work_area_shows_the_last_three_newest_first() {
    let mut steps = run();
    steps.push(WorkbenchStep::new("d", ""));
    let shown: Vec<&str> = shown_steps(&steps).iter().map(|s| s.id.as_ref()).collect();
    assert_eq!(shown, ["d", "c", "b"]);
    assert_eq!(step_text(&steps[3], false), "Done");
    assert_eq!(
        step_text(&WorkbenchStep::new("e", " ").running(true), false),
        "Working…"
    );
}

#[test]
fn many_tools_sum_up_in_the_last_spot() {
    assert_eq!(tool_spots(3), (3, 0));
    assert_eq!(tool_spots(4), (4, 0));
    assert_eq!(tool_spots(6), (3, 3));
    assert_eq!(file_count(1), "1 file");
    assert_eq!(file_count(3), "3 files");
}
