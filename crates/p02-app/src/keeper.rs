//! Her world keeper, for a character who lives in a world while her
//! settings choose it a service: once a turn of hers in which she wrote to
//! the person, and did nothing in her world herself, has ended, one plain
//! completion of its model reads what she wrote, the person's line that
//! began the turn, her world as it stands and what its journal says she did
//! there lately, and answers with what, by her own words, she did there.
//! Each deed it says is done in her world through its own checks, as kept
//! from her words, until the first it refuses. Nothing of it is said to
//! her: she finds her world as her words left it. A model that cannot be
//! asked, or an answer that cannot be used, changes nothing, and the person
//! is told why.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use p02_contracts::{
    LeasedFiles, RoleModelAdapter, StoreError, TextCompletion, TextCompletionRequest,
};
use p02_core::{SpeakerName, Timestamp, VisibleMessage, VisibleMessageRole, ago};
use p02_shared::{Identifier, sentence};
use p02_world::{Deed, Entry, Hand, Kind, LivingWorld, MOST_TIMES, Place, Thing, View, WorldError};
use serde_json::Value;

use crate::daemon::{WeakDaemon, blocking};
use crate::translator::{array_in, called};
use crate::world::in_her_world;

/// The most an answer is asked to hold, ample for its deeds.
const MAX_OUTPUT_CHARS: NonZeroUsize = NonZeroUsize::new(4_096).expect("4,096 is not zero");

/// The most deeds an answer may say.
const MOST_DEEDS: usize = 8;

/// How many of her newest lines of her world's journal the keeper reads.
const LATELY: usize = 6;

/// Why her world was not kept in step, when the keeper's model has no
/// plain completion.
const UNSUPPORTED: &str = "this AI model cannot be asked what she did.";

/// Why her world was not kept in step, when the service's answer held no
/// list of deeds that can be used.
const UNUSABLE: &str = "the AI service did not answer with what she did.";

/// Her keeper as her actor has it: the model it asks, or what that model
/// needs, and her name and the person's, as its request names them.
#[derive(Clone, Debug)]
pub(crate) struct Keeper {
    model: Result<Arc<dyn RoleModelAdapter>, String>,
    her: SpeakerName,
    person: String,
}

/// A deed of hers in her world, as an answer says it.
#[derive(Debug, PartialEq, Eq)]
enum Proposal {
    /// She went to a place, by its id or its name, or somewhere new.
    Go { place: String },
    /// She made a thing of a kind where she is, enough for a number of
    /// times when one is given.
    Make {
        name: String,
        kind: Kind,
        enough: Option<u32>,
    },
    /// She used a thing where she is, by its name.
    Use { thing: String },
    /// She started doing something, in her words.
    Start { what: String },
    /// She went to sleep.
    Sleep,
}

impl Keeper {
    /// Hers, asking `model`, or failing for what it needs, between `her`,
    /// by her display name, and the person who goes by `person`.
    pub(crate) fn new(
        model: Result<Arc<dyn RoleModelAdapter>, String>,
        her: SpeakerName,
        person: &SpeakerName,
    ) -> Self {
        Self {
            model,
            her,
            person: called(person),
        }
    }

    /// Keeps `world`, the world `her` of `daemon` lives in, in step with
    /// `said`, what a turn of hers committed: her world is read first, and
    /// no model is asked while its files are leased; then each deed the
    /// answer says is done in it as kept from her words, in order, under
    /// one lease of its files, until the first it refuses, which is
    /// dropped with the rest, since a later one may lean on it; and the
    /// stream says her world changed once any was done. Nothing is done
    /// once the daemon is gone.
    ///
    /// # Errors
    ///
    /// Why her world was not kept in step, in a sentence the person is
    /// told: what the model needs, the service's failure, an answer that
    /// cannot be used, or her world not reached.
    pub(crate) async fn keep(
        &self,
        daemon: &WeakDaemon,
        her: &Identifier,
        world: &Identifier,
        said: &[VisibleMessage],
    ) -> Result<(), String> {
        let model = self.model.as_ref().map_err(String::clone)?;
        let (reached, id) = (daemon.clone(), her.clone());
        let looked = blocking(move || {
            reached.upgrade().map(|daemon| {
                in_her_world(&daemon, &id, |living, files, now| {
                    Ok((living.view(files, None, now)?, now.clone()))
                })
            })
        })
        .await;
        let Some((view, now)) = looked.transpose()? else {
            return Ok(());
        };
        let request = self.request(&view, her, said, &now);
        let deeds = proposals(model.complete_text(&request).await)?;

        if deeds.is_empty() {
            return Ok(());
        }

        let (reached, id, world) = (daemon.clone(), her.clone(), world.clone());

        blocking(move || {
            let Some(daemon) = reached.upgrade() else {
                return Ok(());
            };

            if in_her_world(&daemon, &id, |living, files, now| {
                kept(living, files, &deeds, now)
            })? {
                daemon.world_changed(&world);
            }

            Ok(())
        })
        .await
    }

    /// What the person is told of her world not kept in step with what she
    /// wrote, for `reason`.
    pub(crate) fn unkept(&self, reason: &str) -> String {
        sentence(&format!(
            "{}'s world was not kept in step with what she wrote: {reason}",
            self.her
        ))
    }

    /// What the keeper is asked of `said`, what a turn of `her`'s
    /// committed, her world being as `view` holds it at `now`.
    fn request(
        &self,
        view: &View,
        her: &Identifier,
        said: &[VisibleMessage],
        now: &Timestamp,
    ) -> TextCompletionRequest {
        TextCompletionRequest {
            instructions: self.instructions(),
            input: self.input(view, her, said, now),
            max_output_chars: MAX_OUTPUT_CHARS,
        }
    }

    /// What the keeper does and how it answers, each a paragraph: the
    /// deeds she can do, with the kinds of her world's things, those that
    /// run out, and how many times one is enough for at most, as her world
    /// has them.
    fn instructions(&self) -> String {
        let Self { her, person, .. } = self;
        let kinds: Vec<&str> = Kind::ALL.into_iter().map(Kind::name).collect();
        let running_out: Vec<&str> = Kind::ALL
            .into_iter()
            .filter(|kind| kind.runs_out())
            .map(Kind::name)
            .collect();
        let deeds = [
            "What she can do in her world, each as one JSON object:".to_owned(),
            "- she went to another place: {\"do\":\"go\",\"place\":\"the place's id, or a name for \
             somewhere new\"}"
                .to_owned(),
            format!(
                "- she made something where she is, and it stays there: \
                 {{\"do\":\"make\",\"name\":\"what it is called\",\"kind\":\"one of {}\",\
                 \"enough\":3}}, where \"enough\" is how many times it is enough for, 1 to \
                 {MOST_TIMES}, for {} only, and is left out otherwise",
                kinds.join(", "),
                running_out.join(" and ")
            ),
            "- she used, ate or drank something that is where she is: \
             {\"do\":\"use\",\"thing\":\"its name as listed\"}"
                .to_owned(),
            "- she started doing something: {\"do\":\"start\",\"what\":\"what, in a few words\"}"
                .to_owned(),
            "- she went to sleep: {\"do\":\"sleep\"}".to_owned(),
        ];

        [
            format!(
                "You keep a world in step with what someone living in it says she does. {her} \
                 lives in a world of her own, and writes messages to {person}. You read the \
                 messages she just wrote and say what, by her own words, she is doing now or has \
                 just done in her world, so that her world shows it. Neither of them sees you."
            ),
            format!(
                "Only what her own messages say she does or did. Not what she plans, offers, \
                 wishes, remembers, imagines or asks about; not what {person} does; and not what \
                 her world already shows she did, which is listed for you. When you are not sure, \
                 leave it out. Most messages change nothing."
            ),
            deeds.join("\n"),
            "Write names and what she is doing in the language she writes in. Answer with a JSON \
             array of these alone, in the order she did them: an empty array when her world stays \
             as it is."
                .to_owned(),
        ]
        .join("\n\n")
    }

    /// What the keeper reads: her world as `view` holds it at `now`, `her`
    /// being whom it was read for, as [`looked`] says it; the person's line
    /// that began the turn, as she read it, for context; and her messages,
    /// in her own words, in their order, of `said`, what the turn
    /// committed.
    fn input(
        &self,
        view: &View,
        her: &Identifier,
        said: &[VisibleMessage],
        now: &Timestamp,
    ) -> String {
        let Self {
            her: name, person, ..
        } = self;
        let line = said
            .iter()
            .find(|message| message.role == VisibleMessageRole::User)
            .map(|line| format!("{person}'s message, for context only:\n\n{}", line.text));
        let written: Vec<&str> = said
            .iter()
            .filter(|message| message.role == VisibleMessageRole::Character)
            .map(|message| message.text.as_str())
            .collect();

        [looked(view, her, now)]
            .into_iter()
            .chain(line)
            .chain([format!(
                "The messages {name} just wrote:\n\n{}",
                written.join("\n\n")
            )])
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

impl Proposal {
    /// The deed `value` says, as outside data: none unless it is an object
    /// of one of the five shapes, each of its fields of its type. A kind
    /// her world does not know, or none, is other, as her own making has
    /// it.
    fn of(value: &Value) -> Option<Self> {
        let text = |field: &str| value.get(field)?.as_str().map(str::to_owned);
        let given = |field: &str| value.get(field).filter(|given| !given.is_null());

        Some(match value.get("do")?.as_str()? {
            "go" => Self::Go {
                place: text("place")?,
            },
            "make" => Self::Make {
                name: text("name")?,
                kind: match given("kind") {
                    Some(kind) => Kind::named(kind.as_str()?).unwrap_or(Kind::OTHER),
                    None => Kind::OTHER,
                },
                enough: match given("enough") {
                    Some(enough) => Some(u32::try_from(enough.as_u64()?).ok()?),
                    None => None,
                },
            },
            "use" => Self::Use {
                thing: text("thing")?,
            },
            "start" => Self::Start {
                what: text("what")?,
            },
            "sleep" => Self::Sleep,
            _ => return None,
        })
    }

    /// Does it in `living`, her world, whose `files` are leased, at `now`,
    /// through the act of hers that does it.
    fn done(
        &self,
        living: &mut LivingWorld,
        files: &mut dyn LeasedFiles,
        now: &Timestamp,
    ) -> Result<(), WorldError> {
        match self {
            Self::Go { place } => {
                living.go(files, place, now)?;
            }
            Self::Make { name, kind, enough } => {
                living.make(files, name, *kind, *enough, now)?;
            }
            Self::Use { thing } => {
                living.use_thing(files, thing, now)?;
            }
            Self::Start { what } => living.start(files, what, now)?,
            Self::Sleep => living.go_to_sleep(files, now)?,
        }

        Ok(())
    }
}

/// What `answer` comes to: the deeds it says she did, in its order, none
/// when her world stays as it is; or why none came, in a sentence. It is
/// the JSON array the answer holds, as [`array_in`] finds it, of at most
/// [`MOST_DEEDS`] objects, each of a deed's shape, what one holds beyond
/// its shape ignored.
fn proposals(answer: TextCompletion) -> Result<Vec<Proposal>, String> {
    array_in(answer, UNSUPPORTED, UNUSABLE)?
        .iter()
        .map(Proposal::of)
        .collect::<Option<Vec<_>>>()
        .filter(|deeds| deeds.len() <= MOST_DEEDS)
        .ok_or_else(|| UNUSABLE.to_owned())
}

/// `deeds` done in `living`, her world, whose `files` are leased, at
/// `now`, as kept from her words, in their order, until the first it
/// refuses, which is dropped with the rest: whether any was done.
///
/// # Errors
///
/// The store's, when it fails.
fn kept(
    living: &mut LivingWorld,
    files: &mut dyn LeasedFiles,
    deeds: &[Proposal],
    now: &Timestamp,
) -> Result<bool, StoreError> {
    living.kept_from_her_words();

    for (count, deed) in deeds.iter().enumerate() {
        match deed.done(living, files, now) {
            Ok(()) => {}
            Err(WorldError::Store(error)) => return Err(error),
            Err(_) => return Ok(count > 0),
        }
    }

    Ok(!deeds.is_empty())
}

/// Her world as `view` holds it at `now`, `her` being whom it was read
/// for, as the keeper reads it, in her words: where she is, with the
/// place's id, what is there, each thing with its kind and how many times
/// it is still enough for when it runs out, the other places, each with
/// its id, and whether she is asleep or what she is doing; then her own
/// newest lines of its journal, at most [`LATELY`], oldest first, each
/// with how long before `now` it was.
fn looked(view: &View, her: &Identifier, now: &Timestamp) -> String {
    let resident = &view.characters[her];
    let named = |place: &Place| format!("{} (\"{}\")", place.name(), place.id());
    let mut world = Vec::new();
    let mut others = Vec::new();

    for (place, things) in &view.places {
        if *place.id() != resident.place {
            others.push(named(place));
            continue;
        }

        let things: Vec<String> = things.iter().map(listed).collect();

        world.push(format!("She is in {}.", named(place)));
        world.push(if things.is_empty() {
            "Nothing is here.".to_owned()
        } else {
            format!("Here: {}.", things.join("; "))
        });
    }

    if !others.is_empty() {
        world.push(format!("Other places: {}.", others.join("; ")));
    }

    world.push(match (&resident.sleep, &resident.doing) {
        (Some(sleep), _) if sleep.asleep => "She is asleep.".to_owned(),
        (_, Some(doing)) => sentence(&format!("What she is doing: {}", doing.what)),
        _ => "She is awake.".to_owned(),
    });

    let hers = Hand::Character(her.clone());
    let mut lately: Vec<String> = view
        .journal
        .iter()
        .filter(|line| line.who == hers)
        .take(LATELY)
        .map(|line| {
            let held = view
                .places
                .iter()
                .any(|(place, _)| place.id().as_str() == line.place.id);

            format!("- {}, {}.", did(line, held), before(&line.when, now))
        })
        .collect();

    lately.reverse();

    format!(
        "Her world now:\n\n{}\n\nWhat she did there lately, oldest first:\n\n{}",
        world.join("\n"),
        if lately.is_empty() {
            "Nothing yet.".to_owned()
        } else {
            lately.join("\n")
        }
    )
}

/// A thing where she is, as the keeper reads it: its name, its kind, and
/// how many times it is still enough for when it runs out.
fn listed(thing: &Thing) -> String {
    let kind = thing.kind().name();

    match thing.enough() {
        Some(enough) => format!("{} ({kind}, {} left)", thing.name(), enough.left),
        None => format!("{} ({kind})", thing.name()),
    }
}

/// What a line of her world's journal says she did, in her words: where
/// she went with its id while her world, as `held` says, still holds it.
fn did(line: &Entry, held: bool) -> String {
    let place = &line.place.name;
    let thing = line.thing.as_ref().map_or("", |thing| thing.name.as_str());

    match line.what {
        Deed::Went if held => format!("Went to {place} (\"{}\")", line.place.id),
        Deed::Went => format!("Went to {place}"),
        Deed::Made => format!("Made {thing} in {place}"),
        Deed::Used => format!("Used {thing} in {place}"),
        Deed::Finished => format!("Used the last of {thing} in {place}"),
        Deed::Left => format!("Left {thing} in {place}"),
        Deed::Removed => format!("Removed {thing} from {place}"),
        Deed::Started => format!("Started {}", line.doing.as_deref().unwrap_or_default()),
        Deed::WentToSleep => "Went to sleep".to_owned(),
        Deed::FellAsleep => "Fell asleep".to_owned(),
        Deed::WokeUp => "Woke up".to_owned(),
    }
}

/// How long before `now` it was `then`, as her notes say a time ago: just
/// now when a clock went back.
fn before(then: &Timestamp, now: &Timestamp) -> String {
    let elapsed = u64::try_from(now.unix_millis() - then.unix_millis()).unwrap_or(0);

    ago(Duration::from_millis(elapsed))
}

#[cfg(test)]
mod tests {
    use p02_contracts::ProviderName;

    use super::*;

    /// What the service answering `text` comes to.
    fn answered(text: &str) -> Result<Vec<Proposal>, String> {
        proposals(TextCompletion::Completed {
            text: text.to_owned(),
            provider: ProviderName::Nvidia,
            model: None,
        })
    }

    /// An answer is the deeds of the JSON array it holds, fenced or not, in
    /// its order, each of one of the five shapes: a kind her world does not
    /// know, or none, is other, and what a deed holds beyond its shape is
    /// ignored; an empty array is nothing to do. An array that holds what
    /// is no deed, a deed missing a field or with one of another type, or
    /// more than eight deeds, and an answer that holds no array, cannot be
    /// used; a blank answer, a failed request and a model with no plain
    /// completion come to nothing, each saying why.
    #[test]
    fn an_answer_is_the_deeds_its_array_holds_each_of_five_shapes_and_nothing_else() {
        let drink = Kind::named("drink").unwrap();

        assert_eq!(
            answered(
                "```json\n[{\"do\":\"go\",\"place\":\"studio\",\"why\":\"she says so\"}, \
                 {\"do\":\"make\",\"name\":\"Tea\",\"kind\":\"drink\",\"enough\":2}, \
                 {\"do\":\"make\",\"name\":\"Kite\",\"kind\":\"toy\"}, \
                 {\"do\":\"make\",\"name\":\"Note\",\"enough\":null}, \
                 {\"do\":\"use\",\"thing\":\"Tea\"}, {\"do\":\"start\",\"what\":\"Drawing\"}, \
                 {\"do\":\"sleep\"}]\n```"
            ),
            Ok(vec![
                Proposal::Go {
                    place: "studio".to_owned()
                },
                Proposal::Make {
                    name: "Tea".to_owned(),
                    kind: drink,
                    enough: Some(2)
                },
                Proposal::Make {
                    name: "Kite".to_owned(),
                    kind: Kind::OTHER,
                    enough: None
                },
                Proposal::Make {
                    name: "Note".to_owned(),
                    kind: Kind::OTHER,
                    enough: None
                },
                Proposal::Use {
                    thing: "Tea".to_owned()
                },
                Proposal::Start {
                    what: "Drawing".to_owned()
                },
                Proposal::Sleep,
            ])
        );
        assert_eq!(answered("Nothing changes: []"), Ok(Vec::new()));

        let nine = format!("[{}]", ["{\"do\":\"sleep\"}"; 9].join(","));

        for unusable in [
            "She made tea.",
            "[\"sleep\"]",
            "[{\"do\":\"fly\"}]",
            "[{\"place\":\"studio\"}]",
            "[{\"do\":\"go\"}]",
            "[{\"do\":\"use\",\"thing\":3}]",
            "[{\"do\":\"make\",\"name\":\"Tea\",\"kind\":7}]",
            "[{\"do\":\"make\",\"name\":\"Tea\",\"enough\":\"2\"}]",
            "[{\"do\":\"make\",\"name\":\"Tea\",\"enough\":-1}]",
            nine.as_str(),
        ] {
            assert_eq!(answered(unusable), Err(UNUSABLE.to_owned()), "{unusable}");
        }

        assert_eq!(
            answered(" \n"),
            Err("the AI service answered with nothing.".to_owned())
        );
        assert_eq!(
            proposals(TextCompletion::Failed {
                reason: "NVIDIA provider HTTP 502".to_owned(),
            }),
            Err("NVIDIA provider HTTP 502".to_owned())
        );
        assert_eq!(
            proposals(TextCompletion::Unsupported),
            Err(UNSUPPORTED.to_owned())
        );
    }
}
