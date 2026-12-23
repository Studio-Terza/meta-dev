use thread_ports::{Spread, Threads};

#[test]
fn work_spread_over_threads_answers_in_the_order_it_was_given() {
    let said = Threads::installed(|| ["c", "a", "b"].spread(|letter| format!("{letter}!")));
    assert_eq!(said.map_err(|unthreaded| unthreaded.to_string()), Ok(["c!", "a!", "b!"].map(str::to_owned).to_vec()));
}

#[test]
fn what_is_sorted_over_threads_comes_back_in_order() {
    assert_eq!(["c", "a", "b"].sorted(), ["a", "b", "c"]);
}

#[test]
fn two_pieces_of_work_run_beside_each_other_make_one_answer() {
    assert_eq!(Threads::both(|| "one", || 'b', |first, second| (first, second)), ("one", 'b'));
}
