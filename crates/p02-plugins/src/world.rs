//! The world package: the world she lives in, which her settings name and
//! the home keeps, and her body there. Its store is that world's files in
//! the home, which her host hands it in the place of a store of her own,
//! beside what her package says of her needs and a way to ask who lives
//! there now, which every read of the world is told, and to say when it
//! changed: a call of hers changed it, or a read found it changed by
//! itself. Before each model call she is told how she is, when there is
//! anything to say, and then where she is, what is there, where each other
//! character living there is, and where else she can go, and, as something
//! she read, what each of the world's plugins tells her, and the passages
//! of the world's lore the person's line brings to mind come back to her as
//! memories of her own, which the call's record names; before that, a turn
//! with a line of the person's tells her world that they wrote, and nothing
//! else of the line. Her tools let her go somewhere, make something
//! where she is, use something there, say what she starts doing and go to
//! sleep, each read and written under the lease of the hook that calls it;
//! any but going to sleep wakes her, and using a thing one of the world's
//! plugins put tells her what the plugin answers, when it answers. A thing
//! the person left or a plugin put she is told of as new the first time she
//! is told what is where it is, with the person's note, and whenever she is
//! told of it, whom it is for when the person left it for one of those
//! living there; nobody tells her who left it, and nothing tells her when
//! it is left or taken away.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use p02_contracts::{
    BeforeRoleModelCallOutput, ContextItem, ContextItemKind, EvidenceKind, EvidenceNote,
    EvidenceStatus, FactoryInput, FileStore, HookContext, LeasedStore, PluginError, ProvidedTool,
    RuntimePlugin, ToolCall, ToolCallOutcome,
};
use p02_core::{CharacterProfile, Timestamp, ago};
use p02_shared::{Identifier, error_chain, sentence};
use p02_world::{
    Here, Kind, LivingWorld, NeedsDefinition, NeedsNow, Passage, Place, Resident, Thing,
    WORLD_PLUGIN, WorldDefinition, WorldError, brought_to_mind,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::host::Factory;
use crate::package::{admitted, leased, rejected, tool};

const GO: &str = "world.go";
const MAKE: &str = "world.make";
const USE: &str = "world.use";
const DO: &str = "world.do";
const SLEEP: &str = "world.sleep";

const GO_DESCRIPTION: &str =
    "Go somewhere in your world: a place by its id, or a name for somewhere new.";
const MAKE_DESCRIPTION: &str = "Make something where you are. It stays there.";
const USE_DESCRIPTION: &str =
    "Use something that is where you are. Eating or drinking something is using it.";
const DO_DESCRIPTION: &str = "Say what you start doing, in a few words.";
const SLEEP_DESCRIPTION: &str = "Go to sleep where you are.";
const NAMED: &str = "What it is called.";

/// What she reads when her world's files fail.
const UNAVAILABLE: &str = "Your world could not be reached just now.";

/// Who lives in her world now: the characters whose settings say so, which
/// the app knows and the world never keeps. Her host's caller supplies it,
/// and the world's plugin asks it each time it reads her world, and tells
/// it when her world changed. Asking does disk work, so a hook asks on the
/// blocking pool.
pub trait LivingThere: Send + Sync + fmt::Debug {
    /// Each character living in her world now, by her id and her name.
    fn now(&self) -> Vec<CharacterProfile>;

    /// Her world changed: a read of it found that something happened there
    /// by itself, or a call of hers changed it.
    fn changed(&self);
}

/// The list's factory of the world, which a host builds itself, handing it
/// the world she lives in, what her package says of her needs and that
/// world's files: built anywhere else, it is refused.
pub(crate) fn create(_input: &FactoryInput<'_>) -> Result<Arc<dyn RuntimePlugin>, PluginError> {
    Err(PluginError::new(format!(
        "{WORLD_PLUGIN} is built by the plugin host, which hands it the world she lives in and \
         that world's files"
    )))
}

/// How a host builds the world she lives in for her, whose package says
/// `needs` of her needs, none when it says she has none: `package`, the
/// world's package, is what its living world is made from when it is not
/// made yet, and brings its plugins and its lore, none when no package of
/// it is here; and `living_there` says who lives there now, and hears when
/// a read found the world changed by itself.
pub(crate) fn factory(
    package: Option<WorldDefinition>,
    needs: Option<NeedsDefinition>,
    living_there: Arc<dyn LivingThere>,
) -> Box<Factory> {
    Box::new(move |_input: &FactoryInput<'_>| {
        let kinds: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();

        Ok(Arc::new(WorldPlugin {
            package: package.clone(),
            needs: needs.clone(),
            living_there: Arc::clone(&living_there),
            tools: vec![
                tool(
                    GO,
                    GO_DESCRIPTION,
                    json!({
                        "type": "object",
                        "properties": {
                            "place": {
                                "type": "string",
                                "description": "The place's id, or a name for somewhere new.",
                            },
                        },
                        "required": ["place"],
                        "additionalProperties": false,
                    }),
                )?,
                tool(
                    MAKE,
                    MAKE_DESCRIPTION,
                    json!({
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "description": NAMED},
                            "kind": {
                                "type": "string",
                                "description": "What kind of thing it is; other when you give \
                                                none.",
                                "enum": kinds,
                            },
                            "enough": {
                                "type": "integer",
                                "description": "How many times it is enough for, when it is food \
                                                or drink: 1 to 12, once when you give none.",
                            },
                        },
                        "required": ["name"],
                        "additionalProperties": false,
                    }),
                )?,
                tool(
                    USE,
                    USE_DESCRIPTION,
                    json!({
                        "type": "object",
                        "properties": {"thing": {"type": "string", "description": NAMED}},
                        "required": ["thing"],
                        "additionalProperties": false,
                    }),
                )?,
                tool(
                    DO,
                    DO_DESCRIPTION,
                    json!({
                        "type": "object",
                        "properties": {
                            "what": {"type": "string", "description": "What you start doing."},
                        },
                        "required": ["what"],
                        "additionalProperties": false,
                    }),
                )?,
                tool(
                    SLEEP,
                    SLEEP_DESCRIPTION,
                    json!({
                        "type": "object",
                        "properties": {},
                        "required": [],
                        "additionalProperties": false,
                    }),
                )?,
            ],
        }) as Arc<dyn RuntimePlugin>)
    })
}

#[derive(Debug)]
struct WorldPlugin {
    /// The package of the world she lives in, which its living world is
    /// made from the first time it is read and which brings its plugins and
    /// its lore; none when none is here.
    package: Option<WorldDefinition>,
    /// What her package says of her needs: none when it says she has none.
    needs: Option<NeedsDefinition>,
    living_there: Arc<dyn LivingThere>,
    tools: Vec<ProvidedTool>,
}

/// A call of one of her tools, its input as the tool's contract admits it.
enum Request {
    Go(Going),
    Make(Making),
    Use(Using),
    Do(Starting),
    Sleep,
}

#[derive(Deserialize)]
struct Going {
    place: String,
}

#[derive(Deserialize)]
struct Making {
    name: String,
    kind: Option<String>,
    enough: Option<u32>,
}

#[derive(Deserialize)]
struct Using {
    thing: String,
}

#[derive(Deserialize)]
struct Starting {
    what: String,
}

/// What a call of hers came to: what she reads, its record, and what of
/// her world's files was passed over.
struct Answered {
    output: Value,
    summary: String,
    passed_over: Vec<String>,
}

#[async_trait]
impl RuntimePlugin for WorldPlugin {
    fn provided_tools(&self) -> &[ProvidedTool] {
        &self.tools
    }

    /// Says how she is, when there is anything to say, then where she is,
    /// what is there, where each other character living there is, where
    /// else she can go and how she goes, makes, uses, starts something and
    /// sleeps, then, each as something she read, what each of the world's
    /// plugins tells her, and then, each as a memory of her own, the
    /// passages of the world's lore the person's line brings to mind, which
    /// its record names; a turn with a line of the person's tells her world
    /// first that they wrote. Telling her is what puts her at the world's
    /// first place while she has none there yet, and what makes a thing new
    /// to her there seen. A read that found the world changed by itself
    /// says so once the lease is let go.
    async fn before_role_model_call(
        &self,
        context: &HookContext,
    ) -> Result<BeforeRoleModelCallOutput, PluginError> {
        let line = context
            .turn_text()
            .and_then(|text| text.current_user_message.as_ref());
        let wrote = line.is_some();
        let (package, needs, living_there, her, now) = (
            self.package.clone(),
            self.needs.clone(),
            Arc::clone(&self.living_there),
            context.turn()?.character.id.clone(),
            Timestamp::now(),
        );
        let told = her.clone();
        let (herself, here, plugins_told, asleep, passed_over, there, happened) =
            leased(store(context)?, move |files| {
                let there = living_there.now();
                let mut living = LivingWorld::read(
                    files,
                    package.as_ref(),
                    &told,
                    needs.as_ref(),
                    &ids(&there),
                    &now,
                )?;

                if wrote {
                    living.person_wrote(files, &now)?;
                }

                let needs = living.needs(files, &now)?;
                let herself = how_she_is(living.her(), needs, &now);
                let here = living.here(files, &now)?;
                let plugins_told = living.tells(files, &now)?;

                Ok((
                    herself,
                    here,
                    plugins_told,
                    living.is_asleep(),
                    living.passed_over().to_vec(),
                    there,
                    living.happened_by_itself(),
                ))
            })
            .await?;

        if happened {
            self.living_there.changed();
        }

        let came = match (&self.package, line) {
            (Some(package), Some(line)) => brought_to_mind(package.lore(), line.as_str()),
            _ => Vec::new(),
        };
        let summary = match herself {
            Some(_) => "Told her how she is and where she is in her world.",
            None => "Told her where she is in her world.",
        };
        let titles: Vec<String> = came
            .iter()
            .map(|passage| passage.title().to_owned())
            .collect();
        let summary = match joined(&titles, "and") {
            Some(titles) => format!(
                "{summary} {}",
                sentence(&format!("{titles} came to her mind"))
            ),
            None => summary.to_owned(),
        };
        let context_items = herself
            .map(|herself| note("herself", herself))
            .into_iter()
            .chain([note("here", noted(&here, &her, &there, asleep))])
            .chain(
                plugins_told
                    .into_iter()
                    .map(|(plugin, lines)| Ok(read(plugin, &lines))),
            )
            .chain(came.into_iter().map(recalled))
            .collect::<Result<_, _>>()?;

        Ok(BeforeRoleModelCallOutput {
            context_items,
            curated_sections: Vec::new(),
            evidence: vec![evidence(
                EvidenceKind::BeforeRoleModelCall,
                summary,
                &passed_over,
            )],
        })
    }

    /// Answers a call of hers under a lease of her world's files: what she
    /// did there, or, refused, why not, in a sentence she reads. A call that
    /// changed her world says so once the lease is let go, and so does a
    /// read that found it changed by itself, whatever the call came to.
    async fn handle_tool_call(
        &self,
        call: &ToolCall,
        context: &HookContext,
    ) -> Result<ToolCallOutcome, PluginError> {
        let request = Request::of(call)?;
        let (package, needs, living_there, her, now) = (
            self.package.clone(),
            self.needs.clone(),
            Arc::clone(&self.living_there),
            context.turn()?.character.id.clone(),
            Timestamp::now(),
        );
        let ran = leased(store(context)?, move |files| {
            let there = living_there.now();
            let mut living = LivingWorld::read(
                files,
                package.as_ref(),
                &her,
                needs.as_ref(),
                &ids(&there),
                &now,
            )?;
            let answered = request.run(files, &mut living, &her, &there, &now);

            Ok((answered, living.happened_by_itself()))
        })
        .await;
        let answered = match ran {
            Ok((answered, happened)) => {
                if happened || answered.is_ok() {
                    self.living_there.changed();
                }

                answered
            }
            Err(failure) => return Ok(unavailable(&failure)),
        };

        Ok(match answered {
            Ok(Answered {
                output,
                summary,
                passed_over,
            }) => ToolCallOutcome::Accepted {
                output,
                evidence: vec![evidence(
                    EvidenceKind::ToolInvocation,
                    summary,
                    &passed_over,
                )],
            },
            Err(refusal) => refused(&refusal),
        })
    }
}

impl Request {
    fn of(call: &ToolCall) -> Result<Self, PluginError> {
        match call.tool_name().as_str() {
            GO => admitted(call).map(Self::Go),
            MAKE => admitted(call).map(Self::Make),
            USE => admitted(call).map(Self::Use),
            DO => admitted(call).map(Self::Do),
            SLEEP => Ok(Self::Sleep),
            other => Err(PluginError::new(format!(
                "the world answers no tool \"{other}\""
            ))),
        }
    }

    /// What the call comes to in `living`, her world as `files` keep it,
    /// read for `her` while `there` live there, at `now`: what she reads,
    /// which says so when it woke her, and its record.
    fn run(
        self,
        files: &mut LeasedStore<'_>,
        living: &mut LivingWorld,
        her: &Identifier,
        there: &[CharacterProfile],
        now: &Timestamp,
    ) -> Result<Answered, WorldError> {
        let asleep = living.is_asleep();
        let (mut output, deed) = match self {
            Self::Go(Going { place }) => {
                let here = living.go(files, &place, now)?;

                (
                    json!({
                        "place": named(&here.place),
                        "here": here
                            .things
                            .iter()
                            .map(|thing| found(thing, her, there))
                            .collect::<Vec<_>>(),
                    }),
                    format!("went to \"{}\"", here.place.id()),
                )
            }
            Self::Make(Making { name, kind, enough }) => {
                let kind = kind.as_deref().and_then(Kind::named).unwrap_or(Kind::OTHER);
                let made = living.make(files, &name, kind, enough, now)?;
                let mut thing = json!({"name": made.thing.name(), "kind": kind.name()});

                if let Some(enough) = made.thing.enough() {
                    thing["enough"] = json!(enough.of);
                }

                (
                    json!({"made": thing, "place": named(&made.place)}),
                    format!("made \"{}\" in \"{}\"", made.thing.name(), made.place.id()),
                )
            }
            Self::Use(Using { thing }) => {
                let used = living.use_thing(files, &thing, now)?;
                let mut thing = with_note(&used.thing, her, there);
                let mut deed = "used";

                if let Some(enough) = used.thing.enough() {
                    thing["left"] = json!(enough.left);

                    if enough.left == 0 {
                        deed = "finished";
                    }
                }

                let mut output = json!({"used": thing});

                if let Some(then) = used.then {
                    output["then"] = json!(then);
                }

                (
                    output,
                    format!(
                        "{deed} \"{}\" in \"{}\"",
                        used.thing.name(),
                        used.place.id()
                    ),
                )
            }
            Self::Do(Starting { what }) => {
                living.start(files, &what, now)?;

                let Resident { place, doing, .. } = living.her();
                let doing = doing
                    .as_ref()
                    .expect("she is doing what she has just started");

                (
                    json!({"doing": doing.what}),
                    format!("started \"{}\" in \"{place}\"", doing.what),
                )
            }
            Self::Sleep => {
                living.go_to_sleep(files, now)?;

                let deed = if asleep {
                    "was asleep already"
                } else {
                    "went to sleep"
                };

                (
                    json!({"asleep": true}),
                    format!("{deed} in \"{}\"", living.her().place),
                )
            }
        };
        let woke = asleep && !living.is_asleep();

        if woke {
            output["woke"] = json!(true);
        }

        let summary = if woke {
            format!("woke and {deed} in her world")
        } else {
            format!("{deed} in her world")
        };

        Ok(Answered {
            output,
            summary: sentence(&summary),
            passed_over: living.passed_over().to_vec(),
        })
    }
}

fn store(context: &HookContext) -> Result<FileStore, PluginError> {
    context.character_file_store().cloned().ok_or_else(|| {
        PluginError::new("World needs the world's files, which its manifest requests as its store")
    })
}

/// A place as she reads of it: its id and its name.
fn named(place: &Place) -> Value {
    json!({"id": place.id(), "name": place.name()})
}

/// A thing as she reads of it: its name, and whom it is for, as `her`
/// reads it, when the person left it for one of those living there.
fn known(thing: &Thing, her: &Identifier, there: &[CharacterProfile]) -> Value {
    let mut said = json!({"name": thing.name()});

    if let Some(whom) = for_whom(thing, her, there) {
        said["for"] = json!(whom);
    }

    said
}

/// A thing as she reads of it again: as [`known`] says it, with the note
/// the person left with it, when they wrote one.
fn with_note(thing: &Thing, her: &Identifier, there: &[CharacterProfile]) -> Value {
    let mut said = known(thing, her, there);

    if let Some(note) = thing.note() {
        said["note"] = json!(note);
    }

    said
}

/// A thing where she arrives, as her going's answer says it: as [`known`]
/// says it, and, when it is new to `her`, that it is, with the person's
/// note.
fn found(thing: &Thing, her: &Identifier, there: &[CharacterProfile]) -> Value {
    if !thing.is_new_to(her) {
        return known(thing, her, there);
    }

    let mut said = with_note(thing, her, there);

    said["new"] = json!(true);
    said
}

/// The ids of `there`, who live in her world.
fn ids(there: &[CharacterProfile]) -> Vec<Identifier> {
    there.iter().map(|character| character.id.clone()).collect()
}

/// The name of the character of id `id`, as those living in her world,
/// `there`, have it: her id's words, when she is none of them.
fn name_of(id: &Identifier, there: &[CharacterProfile]) -> String {
    there
        .iter()
        .find(|character| character.id == *id)
        .map_or_else(
            || id.display_name(),
            |character| character.display_name.to_string(),
        )
}

/// Whom `thing` is for, as `her` reads it: you, when it is for her, or the
/// name of the one it is for, as [`name_of`] gives it; none when the
/// person left it for no one.
fn for_whom(thing: &Thing, her: &Identifier, there: &[CharacterProfile]) -> Option<String> {
    let whom = thing.for_whom()?;

    Some(if whom == her {
        "you".to_owned()
    } else {
        name_of(whom, there)
    })
}

/// One of the world's notes to her, by `id`.
fn note(id: &str, text: String) -> Result<ContextItem, PluginError> {
    let id = Identifier::new(id)
        .map_err(|error| PluginError::with_source("a note of her world's needs an id", error))?;

    Ok(ContextItem::new(id, ContextItemKind::RuntimeNote, text))
}

/// What one of the world's plugins, of id `plugin`, tells her, which she
/// reads as something she looked at: its lines, one to a line.
fn read(plugin: Identifier, lines: &[String]) -> ContextItem {
    ContextItem::new(plugin, ContextItemKind::Resource, lines.join("\n"))
}

/// A passage of the world's lore that came to her mind, which she has as a
/// memory of her own: by `lore.` and its name, the passage whole.
fn recalled(passage: &Passage) -> Result<ContextItem, PluginError> {
    let id = Identifier::new(&format!("lore.{}", passage.name())).map_err(|error| {
        PluginError::with_source("a passage of her world's lore needs an id", error)
    })?;

    Ok(ContextItem::new(
        id,
        ContextItemKind::Memory,
        passage.text(),
    ))
}

/// What she knows of herself at `now`, each only when it is true: that she
/// is asleep, and since when; awake, what she said she is doing, and since
/// when, then how each need of hers at a little or more feels, in their
/// order, while the person has them on. None when there is nothing to say.
fn how_she_is(her: &Resident, needs: Option<NeedsNow>, now: &Timestamp) -> Option<String> {
    if let Some(sleep) = her.sleep.as_ref().filter(|sleep| sleep.asleep) {
        return Some(format!(
            "You are asleep. You fell asleep {}.",
            since(&sleep.since, now)
        ));
    }

    let doing = her.doing.iter().map(|doing| {
        format!(
            "{} You started {}.",
            sentence(&format!("What you are doing: {}", doing.what)),
            since(&doing.since, now)
        )
    });
    let feels = needs
        .filter(|needs| needs.on)
        .into_iter()
        .flat_map(|needs| needs.needs)
        .filter_map(|need| need.feels);
    let said: Vec<String> = doing.chain(feels).collect();

    (!said.is_empty()).then(|| said.join(" "))
}

/// How long before `now` it was `then`, as a person says it: just now when
/// a clock went back.
fn since(then: &Timestamp, now: &Timestamp) -> String {
    let elapsed = u64::try_from(now.unix_millis() - then.unix_millis()).unwrap_or(0);

    ago(Duration::from_millis(elapsed))
}

/// What she knows of where she is: the place, what is there, a thing new to
/// `her` said so, each other character living there, by her name as
/// `there` have it, here with her or in which place, the other places, each
/// by its name and its id, and how she goes, makes, uses and starts
/// something, and, awake, goes to sleep; `asleep`, that any of them wakes
/// her.
fn noted(here: &Here, her: &Identifier, there: &[CharacterProfile], asleep: bool) -> String {
    let mut note = vec![format!("You are in {}.", here.place.name())];

    if !here.things.is_empty() {
        let things: Vec<String> = here
            .things
            .iter()
            .map(|thing| said(thing, her, there))
            .collect();

        note.push(format!("Here: {}.", things.join("; ")));
    }

    note.extend(here.characters.iter().map(|(character, place)| {
        let name = name_of(character, there);

        if place.id() == here.place.id() {
            format!("{name} is here with you.")
        } else {
            format!("{name} is in {}.", place.name())
        }
    }));

    let others: Vec<String> = here
        .others
        .iter()
        .map(|place| format!("{} (\"{}\")", place.name(), place.id()))
        .collect();

    note.push(match joined(&others, "or") {
        None => "You can go somewhere else from here.".to_owned(),
        Some(places) => format!("From here you can go to {places}, or somewhere else."),
    });

    let how = format!(
        "To go, {GO}; to make something where you are, {MAKE}; to use something that is here, \
         {USE}; to say what you start doing, {DO}"
    );

    note.push(if asleep {
        format!("{how}. Any of them wakes you.")
    } else {
        format!("{how}; to go to sleep, {SLEEP}.")
    });
    note.join(" ")
}

/// A thing where she is, as her note says it: by its name, with its kind
/// when she can eat or drink it and how many times are left of it when it
/// runs out, whom it is for when it is for one of those living there, and,
/// the first time she is told of a thing new to `her`, as something that
/// was not there before, with the person's note when they wrote one.
fn said(thing: &Thing, her: &Identifier, there: &[CharacterProfile]) -> String {
    let kind = thing.kind();
    let named = match thing.enough() {
        Some(enough) => format!("{} ({}, {} left)", thing.name(), kind.name(), enough.left),
        None if kind.runs_out() => format!("{} ({})", thing.name(), kind.name()),
        None => thing.name().to_owned(),
    };
    let name = match for_whom(thing, her, there) {
        Some(whom) => format!("{named}, for {whom}"),
        None => named,
    };

    match (thing.is_new_to(her), thing.note()) {
        (false, _) => name,
        (true, None) => format!("{name}, which was not here before"),
        (true, Some(note)) => format!("{name}, which was not here before, with a note: \"{note}\""),
    }
}

/// `items` as a person says them, joined by `conjunction`: `A`, `A or B`,
/// `A, B or C`; none when there are none.
fn joined(items: &[String], conjunction: &str) -> Option<String> {
    let (last, rest) = items.split_last()?;

    Some(if rest.is_empty() {
        last.clone()
    } else {
        format!("{} {conjunction} {last}", rest.join(", "))
    })
}

/// The record of a hook that stood, and what of her world's files it passed
/// over, which makes it degraded.
fn evidence(kind: EvidenceKind, summary: String, passed_over: &[String]) -> EvidenceNote {
    if passed_over.is_empty() {
        EvidenceNote::new(kind, EvidenceStatus::Accepted, summary)
    } else {
        EvidenceNote::new(
            kind,
            EvidenceStatus::Degraded,
            passed_over
                .iter()
                .fold(summary, |said, why| format!("{said} {}", sentence(why))),
        )
    }
}

/// A call her world refused, in the sentence she reads, with what is where
/// she is when what she named is not.
fn refused(refusal: &WorldError) -> ToolCallOutcome {
    let reason = match refusal {
        WorldError::Name => "invalid_name",
        WorldError::Doing => "invalid_doing",
        WorldError::Times(_) => "invalid_times",
        WorldError::NoRoomForPlace | WorldError::NoRoomForThing { .. } => "no_room",
        WorldError::NotHere { .. } => "thing_not_found",
        WorldError::Store(error) => return unavailable(error),
    };
    let said = sentence(&refusal.to_string());
    let message = match refusal {
        WorldError::NotHere { here, .. } if here.is_empty() => format!("{said} Nothing is here."),
        WorldError::NotHere { here, .. } => format!("{said} Here: {}.", here.join("; ")),
        _ => said,
    };

    rejected(reason, message.clone(), &message)
}

/// A call her world's files failed, said to her plainly, and why in its
/// record.
fn unavailable(failure: &dyn std::error::Error) -> ToolCallOutcome {
    rejected(
        "world_unavailable",
        UNAVAILABLE.to_owned(),
        &format!(
            "Her world's files failed: {}",
            sentence(&error_chain(failure))
        ),
    )
}
