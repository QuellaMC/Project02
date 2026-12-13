//! Fishing, Sevenlock's rod by the bench at the quay: she casts, and twenty
//! to forty minutes on a fish bites and is left at the quay.

use jiff::civil::date;
use p02_core::Timestamp;
use p02_shared::Identifier;
use p02_world::{Enough, Hand, Kind, Thing};

use crate::support::{
    Files, at, at_the_quay, first_morning, mira, read, told, use_at_the_quay, wakes, wren,
};

const MINUTE: i64 = 60 * 1_000;
const ROD: &str = "Fishing rod";

/// Fishing's things at the quay at `now`, in the order they came.
fn left_by_fishing(files: &mut Files, now: &Timestamp) -> Vec<Thing> {
    let fishing = Hand::Plugin(Identifier::new("fishing").unwrap());

    at_the_quay(files, now)
        .into_iter()
        .filter(|thing| *thing.from() == fishing)
        .collect()
}

/// The rod is at the quay from the first; her cast sets a bite for her
/// alone, which leaves a fish at the quay, of what lives in a canal, and
/// she is told of her line and then of her fish, Mira of neither.
#[test]
fn she_casts_and_a_fish_bites_for_her_alone_and_is_left_at_the_quay() {
    let mut files = Files::default();
    let cast = first_morning();

    read(&mut files, &wren(), &cast);

    let [rod]: [Thing; 1] = left_by_fishing(&mut files, &cast).try_into().unwrap();

    assert_eq!(
        (rod.name(), rod.kind(), rod.enough()),
        (ROD, Kind::OTHER, None)
    );
    assert_eq!(
        use_at_the_quay(&mut files, &wren(), ROD, &cast).as_deref(),
        Some("You cast your line into the canal.")
    );
    assert_eq!(
        told(&mut files, &wren(), "fishing", &cast),
        ["Your line is in the water off the quay."]
    );
    assert_eq!(told(&mut files, &mira(), "fishing", &cast), [] as [&str; 0]);

    let thursday = at(date(212, 3, 26).at(10, 0, 0, 0));
    let bite = wakes(&files, &wren()).unwrap();

    assert!(
        (20 * MINUTE..=40 * MINUTE).contains(&(bite.unix_millis() - cast.unix_millis())),
        "{bite:?}"
    );
    assert_eq!(wakes(&files, &mira()), Some(thursday.clone()));

    let [_, fish]: [Thing; 2] = left_by_fishing(&mut files, &bite).try_into().unwrap();

    assert!(
        ["Perch", "Roach", "Bream", "Tench", "Gudgeon"].contains(&fish.name()),
        "{fish:?}"
    );
    assert_eq!(
        (fish.kind(), fish.icon()),
        (Kind::named("food").unwrap(), "fish")
    );
    assert!(
        matches!(fish.enough(), Some(Enough { left: 1 | 2, .. })),
        "{fish:?}"
    );
    assert_eq!(
        told(&mut files, &wren(), "fishing", &bite),
        [format!(
            "Your line took a {}, and it is on the quay.",
            fish.name().to_lowercase()
        )]
    );
    assert_eq!(told(&mut files, &mira(), "fishing", &bite), [] as [&str; 0]);
    assert_eq!(wakes(&files, &wren()), Some(thursday));
    assert_eq!(
        use_at_the_quay(&mut files, &wren(), fish.name(), &bite),
        None
    );
}

/// Her next catch takes the place of her last one still at the quay, so
/// that the fish she does not eat never heap up there.
#[test]
fn her_next_catch_takes_the_place_of_her_last() {
    let mut files = Files::default();
    let cast = first_morning();

    read(&mut files, &wren(), &cast);
    use_at_the_quay(&mut files, &wren(), ROD, &cast);

    let bite = wakes(&files, &wren()).unwrap();

    use_at_the_quay(&mut files, &wren(), ROD, &bite);

    let next_bite = wakes(&files, &wren()).unwrap();
    let left = left_by_fishing(&mut files, &next_bite);

    assert_eq!(left.len(), 2, "{left:?}");
    assert_eq!(left[0].name(), ROD);
}

/// With her line in the water, a second cast is not made; in the heart of
/// winter the canal is frozen and there is nowhere to cast.
#[test]
fn she_cannot_cast_twice_nor_on_the_frozen_canal() {
    let mut files = Files::default();
    let cast = first_morning();
    let frozen = at(date(213, 1, 15).at(9, 0, 0, 0));

    read(&mut files, &wren(), &cast);
    use_at_the_quay(&mut files, &wren(), ROD, &cast);

    let bite = wakes(&files, &wren());

    assert_eq!(
        use_at_the_quay(
            &mut files,
            &wren(),
            ROD,
            &at(date(212, 3, 21).at(9, 10, 0, 0))
        )
        .as_deref(),
        Some("Your line is already in the water.")
    );
    assert_eq!(wakes(&files, &wren()), bite);
    assert_eq!(
        use_at_the_quay(&mut files, &wren(), ROD, &frozen).as_deref(),
        Some("The canal is frozen, and there is nowhere to cast.")
    );
    assert_eq!(
        wakes(&files, &wren()),
        Some(at(date(213, 1, 21).at(10, 0, 0, 0)))
    );
}
