use std::time::Duration;

use number_ports::Count;
use pipeline::Measure;
use port_core::Serve;
use test_failure::{Drawn, Exit, Failed, Passed};
use timer_ports::{Deadline, Due, Elapsed, Minutes, Now, Pause, SystemClock, Timeout, Unit, Unspanned, Wall};

#[test]
fn walls_measure_never_negative_spans_that_add() {
    let second = 1_000_000_000;
    let [early, late] = [2, 5].map(|seconds| Wall::new(seconds * second));
    let spans =
        [late.since(early), early.since(late), late.since(early).joined(Elapsed::from(Duration::from_millis(40)))];
    assert_eq!(spans.map(Duration::from), [3000, 0, 3040].map(Duration::from_millis));
    assert_eq!("2.5".parse::<Elapsed>().map(Wall::unix), Ok(Wall::new(5 * second / 2)));
    assert_eq!("-1".parse::<Elapsed>(), Err(Unspanned));
}

#[test]
fn a_span_counts_the_whole_units_it_holds_and_a_minute_holds_sixty_seconds() {
    let span = Elapsed::from(Duration::from_millis(2_900));
    assert_eq!([Unit::Seconds, Unit::Micros].map(|unit| span.whole(unit)), [2, 2_900_000].map(Count::new));
    assert_eq!(Elapsed::from(Minutes::new(2)).whole(Unit::Seconds), Count::new(120));
}

#[test]
fn every_rendered_value_reads_back_as_it_was_rendered() -> Result<Exit, Failed> {
    Passed::parsed::<Wall>(&Drawn::any())
}

#[test]
fn a_wall_reads_from_rfc_3339_in_any_offset_and_shows_back_in_utc() {
    let read = ["2026-12-01T18:00:00Z", "2026-12-01T19:30:00.5+01:30", "18:00", ""].map(str::parse::<Wall>);
    let [whole, half, zoneless, empty] = read.map(|wall| wall.map_err(|unstamped| unstamped.to_string()));
    let shown = [&whole, &half].map(|wall| wall.as_ref().map(ToString::to_string));
    assert_eq!(shown, [Ok("2026-12-01T18:00:00Z".to_owned()), Ok("2026-12-01T18:00:00.500Z".to_owned())]);
    assert!(
        [zoneless, empty].iter().all(|refused| matches!(refused, Err(why) if why.contains("not an RFC 3339 time: ")))
    );
    assert_eq!(
        half.map(|at| at.since(Wall::new(0))),
        whole.map(|at| at.since(Wall::new(0)).joined(Elapsed::from(Duration::from_millis(500))))
    );
}

#[test]
fn a_deadline_is_pending_before_its_timeout_and_passed_from_it_on() {
    let second = 1_000_000_000;
    let start = Wall::new(100 * second);
    let deadline = Deadline::after(start, Timeout::new(60));
    let at = [59, 60, 61].map(|seconds| deadline.due(Wall::new((100 + seconds) * second)));
    let left = [0, 59, 60, 61].map(|seconds| deadline.left(Wall::new((100 + seconds) * second)));
    assert_eq!(at, [Due::Pending, Due::Passed, Due::Passed]);
    assert_eq!(left.map(|span| Duration::from(span).as_secs()), [60, 1, 0, 0]);
    assert_eq!(start.after(Elapsed::from(Duration::MAX)), Wall::new(i64::MAX));
}

#[test]
fn a_span_is_within_its_timeout_until_the_timeout_is_reached_and_passed_from_it_on() {
    let timeout = Timeout::new(60);
    let spent = [59, 60, 61].map(|seconds| Elapsed::from(Duration::from_secs(seconds)));
    assert_eq!(spent.map(|since| Due::within(since, timeout)), [Due::Pending, Due::Passed, Due::Passed]);
}

#[test]
fn a_deadline_cuts_itself_into_slices_of_what_is_left_and_runs_out_once_it_has_passed() {
    let second = 1_000_000_000;
    let start = Wall::new(100 * second);
    let deadline = Deadline::after(start, Timeout::new(90));
    let cut =
        [0, 30, 31, 89, 90, 120].map(|seconds| deadline.slice(Wall::new((100 + seconds) * second), Timeout::new(60)));
    assert_eq!(
        cut.map(|slice| slice.map(|span| Duration::from(span).as_secs())),
        [Some(60), Some(60), Some(59), Some(1), None, None]
    );
}

#[test]
fn the_system_clock_moves_forward_across_a_pause_of_whole_seconds() {
    assert_eq!(Duration::from(Pause::new(3)), Duration::from_secs(3));
    let first = SystemClock.ask(Now);
    let paused = SystemClock.ask(Pause::new(0));
    assert!(first <= paused && paused <= SystemClock.ask(Now));
}
