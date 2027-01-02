use std::time::Duration;

use grammar::Spelt;
use newtype::Newtype;
use timer_ports::{Deadline, Elapsed, Seconds, Timeout, Wall};

const SECOND: i64 = 1_000_000_000;

#[test]
fn walls_measure_never_negative_spans_counted_in_whole_seconds() {
    let [early, late] = [2, 5].map(|seconds| Wall::new(seconds * SECOND));
    let spans = [late.since(early), early.since(late)];
    assert_eq!(spans, [3, 0].map(|seconds| Elapsed::from(Duration::from_secs(seconds))));
    assert_eq!(Seconds::from(Elapsed::from(Duration::from_millis(2500))).to_string(), "2");
}

#[test]
fn a_wall_reads_from_rfc_3339_in_any_offset_and_shows_back_in_utc() {
    let read = ["2026-12-01T18:00:00Z", "2026-12-01T19:30:00.5+01:30", "18:00", ""].map(Wall::spelled);
    assert_eq!(
        read.map(|wall| wall.map(|at| at.to_string())),
        [Some("2026-12-01T18:00:00Z".to_owned()), Some("2026-12-01T18:00:00.500Z".to_owned()), None, None]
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
fn a_deadline_cuts_itself_into_slices_of_what_is_left_and_runs_out_once_it_has_passed() {
    let start = Wall::new(100 * SECOND);
    let deadline = Deadline::after(start, Timeout::new(90));
    let minute = Elapsed::from(Timeout::new(60));
    let cut = [0, 30, 31, 89, 90, 120].map(|seconds| deadline.slice(Wall::new((100 + seconds) * SECOND), minute));
    let expected = [Some(60), Some(60), Some(59), Some(1), None, None];
    assert_eq!(cut, expected.map(|slice| slice.map(|seconds| Elapsed::from(Duration::from_secs(seconds)))));
}
