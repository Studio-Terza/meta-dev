use std::time::Duration;

use grammar::Spelt;
use json_ports::{Format, Json, JsonFailure};
use newtype::Newtype;
use pipeline::Measure;
use port_core::Run;
use timer_ports::{
    Deadline, Due, Elapsed, ExactSeconds, Milliseconds, Now, Pause, Seconds, SystemClock, Timeout, Wall,
};

const SECOND: i64 = 1_000_000_000;

#[test]
fn walls_measure_never_negative_spans_that_add() {
    let [early, late] = [2, 5].map(|seconds| Wall::new(seconds * SECOND));
    let spans =
        [late.since(early), early.since(late), late.since(early).joined(Elapsed::from(Duration::from_millis(40)))];
    assert_eq!(spans, [3000, 0, 3040].map(|millis| Elapsed::from(Duration::from_millis(millis))));
    let began = ["2.5\n", "-1", "soon"].map(|text| text.parse::<ExactSeconds>().map(ExactSeconds::began));
    let shown = began.map(|read| read.map_err(|unread| unread.to_string()));
    let unread = "expected value at line 1 column 1".to_owned();
    assert_eq!(shown, [Ok(Some(Wall::new(5 * SECOND / 2))), Ok(None), Err(unread)]);
}

#[test]
fn a_span_counts_itself_in_seconds_whole_or_exact_and_is_written_in_microseconds() {
    let span = Elapsed::from(Duration::from_millis(2500));
    assert_eq!(Seconds::from(span).to_string(), "2");
    assert!(Json::Compact.written(&span).is_ok_and(|text| text.to_string() == "2500000"));
    assert_eq!(ExactSeconds::from(span).to_string(), "2.5");
    assert_eq!(Elapsed::try_from(ExactSeconds::from(span)), Ok(span));
}

#[test]
fn milliseconds_read_back_as_they_are_written_and_never_fall_below_none() {
    let less = |from: &str, taken: &str| -> Result<String, JsonFailure> {
        let left = Json::read::<Milliseconds>(from)?.less(Json::read(taken)?);
        Json::Compact.written(&left).map(|text| text.to_string())
    };
    let left = [("2500", "0"), ("2500", "40"), ("40", "2500")].map(|(from, taken)| less(from, taken));
    assert_eq!(left.map(|read| read.map_err(|unread| unread.to_string())), ["2500", "2460", "0"].map(|n| Ok(n.into())));
    assert!(less("-1", "0").is_err());
}

#[test]
fn a_pause_within_a_span_is_its_whole_seconds_from_one_to_sixty() {
    let within = |millis| Pause::within(Elapsed::from(Duration::from_millis(millis)));
    assert_eq!([0, 1_999, 2_500, 60_000, 600_000].map(within), [1, 1, 2, 60, 60].map(Pause::new));
}

test_failure::round_trips! {
    parsed Wall => test_failure::Drawn::any();
}

#[test]
fn a_wall_reads_from_rfc_3339_in_any_offset_and_shows_back_in_utc() {
    let read = ["2026-12-01T18:00:00Z", "2026-12-01T19:30:00.5+01:30", "18:00", ""].map(Wall::spelled);
    assert_eq!(
        read.map(|wall| wall.map(|at| at.to_string())),
        [Some("2026-12-01T18:00:00Z".to_owned()), Some("2026-12-01T18:00:00.500Z".to_owned()), None, None]
    );
    assert_eq!(
        read[1].map(|half| half.since(Wall::new(0))),
        read[0].map(|whole| whole.since(Wall::new(0)).joined(Elapsed::from(Duration::from_millis(500))))
    );
}

#[test]
fn a_timeout_reads_as_counts_of_hours_minutes_and_seconds_that_add() {
    let texts = ["90s", "45m", "2h", "1h30m", "0s", "4294967295s"];
    let seconds = [90, 2_700, 7_200, 5_400, 0, u32::MAX];
    assert_eq!(texts.map(Timeout::spelled), seconds.map(|read| Some(Timeout::new(read))));
    let unread = ["5", "m", "1d", "", "4294967296s", "4294967295h", "4294967295s1s", "1h 5m"];
    assert_eq!(unread.map(Timeout::spelled), [None; 8]);
}

#[test]
fn a_deadline_is_pending_before_its_timeout_and_passed_from_it_on() {
    let start = Wall::new(100 * SECOND);
    let deadline = Deadline::after(start, Timeout::new(60));
    let at = [59, 60, 61].map(|seconds| deadline.due(Wall::new((100 + seconds) * SECOND)));
    let left = [0, 59, 60, 61].map(|seconds| deadline.left(Wall::new((100 + seconds) * SECOND)));
    assert_eq!(at, [Due::Pending, Due::Passed, Due::Passed]);
    assert_eq!(left, [60, 1, 0, 0].map(|seconds| Elapsed::from(Duration::from_secs(seconds))));
    assert_eq!(start.after(Elapsed::from(Duration::MAX)), Wall::new(i64::MAX));
}

#[test]
fn a_deadline_cuts_itself_into_slices_of_what_is_left_and_runs_out_once_it_has_passed() {
    let start = Wall::new(100 * SECOND);
    let deadline = Deadline::after(start, Timeout::new(90));
    let cut =
        [0, 30, 31, 89, 90, 120].map(|seconds| deadline.slice(Wall::new((100 + seconds) * SECOND), Timeout::new(60)));
    let expected = [Some(60), Some(60), Some(59), Some(1), None, None];
    assert_eq!(cut, expected.map(|slice| slice.map(|seconds| Elapsed::from(Duration::from_secs(seconds)))));
}

#[test]
fn the_system_clock_moves_forward_across_a_pause_of_whole_seconds() {
    assert_eq!(Duration::from(Pause::new(3)), Duration::from_secs(3));
    let run = Run::root();
    let forward = {
        let clock = run.port(SystemClock);
        let first = clock.ask(Now);
        let paused = clock.ask(Pause::new(0));
        [paused >= first, clock.ask(Now) >= paused]
    };
    assert_eq!(forward, [true, true]);
    let snapshot = run.finish();
    assert_eq!(snapshot.to_string(), "timer_ports::clock::Now 2, timer_ports::wall::Pause 1");
}
