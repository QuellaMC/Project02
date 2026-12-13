//! The Barge, Sevenlock's packet barge: the Heron comes up the locks on
//! Thursday mornings, unless the canal is frozen, and leaves the post and
//! the week's things at the quay, taking away what is left of last week's.

use jiff::civil::date;
use p02_core::Timestamp;
use p02_shared::Identifier;
use p02_world::Hand;

use crate::support::{
    Files, at, at_the_quay, first_morning, read, told, use_at_the_quay, wakes, wren,
};

/// What of the Barge's is at the quay at `now`, each thing as she reads it:
/// its name, its kind, and how many times of it are left when it runs out.
fn left_by_the_barge(files: &mut Files, now: &Timestamp) -> Vec<String> {
    let barge = Hand::Plugin(Identifier::new("barge").unwrap());

    at_the_quay(files, now)
        .into_iter()
        .filter(|thing| *thing.from() == barge)
        .map(|thing| match thing.enough() {
            Some(enough) => format!(
                "{} ({}, {} left)",
                thing.name(),
                thing.kind().name(),
                enough.left
            ),
            None => format!("{} ({})", thing.name(), thing.kind().name()),
        })
        .collect()
}

/// From its first Saturday the Heron is awaited on Thursday at ten; that
/// morning it has left the post and the week's things, and she is told so;
/// on Wednesday she is told it is due; and the next Thursday what was left
/// of last week's is gone, and this week's is there.
#[test]
fn on_thursday_mornings_the_heron_leaves_the_post_and_the_weeks_things_and_takes_last_weeks_away() {
    let mut files = Files::default();
    let thursday = at(date(212, 3, 26).at(11, 0, 0, 0));
    let wednesday = at(date(212, 4, 1).at(18, 0, 0, 0));

    read(&mut files, &wren(), &first_morning());
    assert_eq!(
        wakes(&files, &wren()),
        Some(at(date(212, 3, 26).at(10, 0, 0, 0)))
    );
    assert_eq!(
        left_by_the_barge(&mut files, &first_morning()),
        [] as [&str; 0]
    );
    assert_eq!(
        left_by_the_barge(&mut files, &thursday),
        [
            "Sack of post (letter)",
            "Salt herring (food, 3 left)",
            "Dried figs (food, 4 left)",
            "Black tea (drink, 4 left)",
        ]
    );
    assert_eq!(
        told(&mut files, &wren(), "barge", &thursday),
        [
            "The Heron came up from the Lower Reach this morning and left the post, salt herring, \
             dried figs and black tea on the quay."
        ]
    );
    assert_eq!(
        wakes(&files, &wren()),
        Some(at(date(212, 4, 2).at(10, 0, 0, 0)))
    );
    assert_eq!(
        told(&mut files, &wren(), "barge", &wednesday),
        ["The Heron is due tomorrow."]
    );
    assert_eq!(
        left_by_the_barge(&mut files, &at(date(212, 4, 2).at(11, 0, 0, 0))),
        [
            "Sack of post (letter)",
            "Dried figs (food, 4 left)",
            "Smoked sausage (food, 3 left)",
            "Black tea (drink, 4 left)",
        ]
    );
}

/// The Heron came last on the last day of the year; in the heart of
/// winter, a Thursday morning brings nothing and takes nothing away, and
/// it is awaited on the next.
#[test]
fn while_the_canal_is_frozen_the_heron_brings_nothing_and_no_boat_comes() {
    let mut files = Files::default();
    let frozen = at(date(213, 1, 7).at(11, 0, 0, 0));

    read(&mut files, &wren(), &first_morning());
    use_at_the_quay(
        &mut files,
        &wren(),
        "Oranges",
        &at(date(212, 12, 31).at(11, 0, 0, 0)),
    );
    assert_eq!(
        left_by_the_barge(&mut files, &frozen),
        [
            "Sack of post (letter)",
            "Oranges (food, 3 left)",
            "Salt herring (food, 3 left)",
            "Red wine (drink, 3 left)",
        ]
    );
    assert_eq!(
        told(&mut files, &wren(), "barge", &frozen),
        ["The canal is frozen, and no boat comes up or down."]
    );
    assert_eq!(
        wakes(&files, &wren()),
        Some(at(date(213, 1, 14).at(10, 0, 0, 0)))
    );
}

/// The sack of post holds the week's letters, and now and then one with no
/// street on it; what she eats or drinks of what the Heron brought, it says
/// nothing of.
#[test]
fn she_opens_the_sack_of_post_and_reads_what_is_in_it() {
    let mut files = Files::default();
    let thursday = at(date(212, 6, 4).at(11, 0, 0, 0));

    read(&mut files, &wren(), &first_morning());
    assert_eq!(
        use_at_the_quay(&mut files, &wren(), "Sack of post", &thursday).as_deref(),
        Some("There are 47 letters in the sack, and one of them has no street on it.")
    );
    assert_eq!(
        use_at_the_quay(&mut files, &wren(), "Red wine", &thursday),
        None
    );
}
