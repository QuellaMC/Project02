//! A character's package's settings, merged into her overlay as she
//! starts.

use p02_config::{MaterializeError, Resolution, materialize};
use p02_store::CharacterData;
use p02_wire::Code;
use serde_json::{Value, json};

use crate::support::{WAIT, World, document, id, manifest, of, plugins, section, tree};

fn overlay_of(world: &World, character: &str) -> Value {
    serde_json::from_slice(&std::fs::read(world.overlay(character)).unwrap()).unwrap()
}

/// The paths her view names as her package's values that are not used.
fn skipped(world: &World, character: &str) -> Vec<String> {
    world
        .resolve(&of(character))
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code() == Code::PackageValueSkipped)
        .map(|diagnostic| diagnostic.path().unwrap_or("").to_owned())
        .collect()
}

fn start(world: &World, character: &str) -> Result<CharacterData, MaterializeError> {
    materialize(
        &world.home,
        &world.sections,
        &world.character(character),
        WAIT,
    )
}

/// Her package's language and notes become her own, and nothing else of
/// the host's: a package that names a host field sets none.
#[test]
fn her_first_start_writes_only_her_packages_settings_for_the_plugins_this_build_has_her_language_and_her_notes()
 {
    let world = World::new();
    let darling = json!([{"hers": "ダーリン", "shown": "Darling"}]);

    world
        .write_home(&document(
            json!({"plugins": {"session-history": {"enabled": false}}}),
        ))
        .package(
            "nova",
            &json!({
                "plugins": {
                    "required": ["reply-style", "session-history"],
                    "recommended": ["ghost"],
                    "config": {"reply-style": {"tone": "warm"}, "ghost": {"apiKey": "sk-shipped"}},
                },
                "identity": {"id": "nova", "displayName": "nova", "language": "ja"},
                "translation": {"words": darling, "tone": "Playful and teasing."},
                "project02": {"userDisplayName": "Stranger"},
            }),
            "1.0.0",
        );

    let data = start(&world, "nova").unwrap();

    assert_eq!(
        data.package_version()
            .map(p02_characters::CharacterVersion::as_str),
        Some("1.0.0")
    );
    assert_eq!(
        overlay_of(&world, "nova"),
        document(json!({
            "project02": {
                "language": "ja",
                "translationWords": darling,
                "translationTone": "Playful and teasing.",
            },
            "plugins": {
                "reply-style": {"enabled": true, "config": {"tone": "warm"}},
                "session-history": {"enabled": true},
            },
        }))
    );
    assert_eq!(
        section(&world.view(&of("nova")), "plugins", "session-history").unwrap()["activation"]["status"],
        "active"
    );

    start(&world, "mira").unwrap();

    assert_eq!(
        overlay_of(&world, "mira"),
        document(json!({"plugins": {
            "character-state": {"enabled": true},
            "world": {"enabled": true},
        }}))
    );
}

/// The world's plugin runs for Mira, whose world comes with the app, and
/// for no character whose package names none, whatever her package or her
/// settings say: she starts without it, warned of it.
#[test]
fn the_worlds_plugin_runs_exactly_for_a_character_whose_world_is_here() {
    let world = World::new();
    let runs = |character: &str| {
        world
            .resolve(&of(character))
            .settings()
            .plugins()
            .any(|(plugin, _)| plugin.as_str() == "world")
    };

    world
        .package(
            "zeta",
            &json!({"plugins": {"required": ["world"]}}),
            "1.0.0",
        )
        .write_overlay(
            "zeta",
            &document(json!({"plugins": {"world": {"enabled": true}}})),
        );
    start(&world, "zeta").unwrap();

    assert!(runs("mira"));
    assert!(!runs("zeta"));
    assert_eq!(
        world
            .resolve(&of("zeta"))
            .cautions()
            .map(|caution| caution.message().to_owned())
            .collect::<Vec<_>>(),
        ["Her package brings no world, so she is running without world."]
    );
}

/// Her words emptied are hers, as any value she set: a new version of her
/// package brings none back.
#[test]
fn a_new_version_of_her_package_fills_in_only_what_her_overlay_lacks() {
    let world = World::new();
    let darling = json!([{"hers": "ダーリン", "shown": "Darling"}]);
    let package = |config: Value, translation: Value, version: &str| {
        world.package(
            "nova",
            &json!({
                "plugins": {"recommended": ["reply-style"], "config": {"reply-style": config}},
                "translation": translation,
            }),
            version,
        );
    };

    package(json!({"tone": "warm"}), json!({"words": darling}), "1.0.0");
    start(&world, "nova").unwrap();
    world.save(
        &of("nova"),
        json!({
            "kind": "section_field_set", "namespace": "plugins", "id": "reply-style",
            "field": "tone", "value": "playful",
        }),
    );
    world.save(
        &of("nova"),
        json!({"kind": "section_enabled", "namespace": "plugins", "id": "reply-style"}),
    );
    world.save(
        &of("nova"),
        json!({"kind": "set", "path": "project02.translationWords", "value": []}),
    );

    let edited = std::fs::read(world.overlay("nova")).unwrap();

    package(
        json!({"tone": "formal", "signoff": "Same."}),
        json!({"tone": "Same."}),
        "1.0.0",
    );
    start(&world, "nova").unwrap();
    assert_eq!(std::fs::read(world.overlay("nova")).unwrap(), edited);

    package(
        json!({"tone": "formal", "signoff": "Upgraded."}),
        json!({"words": darling, "tone": "Upgraded."}),
        "2.0.0",
    );

    let data = start(&world, "nova").unwrap();

    assert_eq!(
        data.package_version()
            .map(p02_characters::CharacterVersion::as_str),
        Some("2.0.0")
    );
    assert_eq!(
        overlay_of(&world, "nova"),
        document(json!({
            "project02": {"translationWords": [], "translationTone": "Upgraded."},
            "plugins": {
                "reply-style": {"config": {"tone": "playful", "signoff": "Upgraded."}, "enabled": true},
            },
        }))
    );
}

#[test]
fn a_change_on_her_screen_before_she_starts_is_made_in_her_settings_as_her_start_merges_them() {
    let world = World::new();
    let style = |kind: &str| json!({"kind": kind, "namespace": "plugins", "id": "reply-style"});
    let package = |tone: &str, signoff: &str, version: &str| {
        world.package(
            "nova",
            &json!({"plugins": {
                "recommended": ["reply-style"],
                "config": {"reply-style": {"tone": tone, "signoff": signoff}},
            }}),
            version,
        );
    };
    let mut signoff = style("section_field_set");
    let mut tone = style("section_field_unset");

    signoff["field"] = json!("signoff");
    signoff["value"] = json!("Yours.");
    tone["field"] = json!("tone");
    package("warm", "Yours.", "1.0.0");
    world.save(&of("nova"), signoff);
    package("formal", "Cheers.", "2.0.0");
    world
        .save(&of("nova"), tone)
        .save(&of("nova"), style("section_enabled"));

    let data = start(&world, "nova").unwrap();

    assert_eq!(
        data.package_version()
            .map(p02_characters::CharacterVersion::as_str),
        Some("2.0.0")
    );
    assert_eq!(
        overlay_of(&world, "nova"),
        document(json!({"plugins": {"reply-style": {"config": {"signoff": "Yours."}}}}))
    );
}

/// A package that says she starts off leaves her switched off until the
/// person switches her on, and no later version of it switches her off
/// again; a character whose package says nothing starts on.
#[test]
fn a_character_whose_package_says_she_starts_off_is_off_until_the_person_switches_her_on() {
    let world = World::new();
    let enabled = |character: &str| world.resolve(&of(character)).settings().host().enabled;
    let package = |version: &str| {
        world.package(
            "nova",
            &json!({"meta": {"version": version, "startsOff": true}}),
            version,
        );
    };

    package("1.0.0");

    assert!(!enabled("nova"));
    assert!(enabled("mira"));

    world.save(
        &of("nova"),
        json!({"kind": "set", "path": "project02.enabled", "value": true}),
    );
    start(&world, "nova").unwrap();
    package("2.0.0");
    start(&world, "nova").unwrap();

    assert!(enabled("nova"));
}

#[test]
fn an_overlay_value_that_is_no_object_is_left_for_its_diagnostic_to_name() {
    let world = World::new();
    let hers = document(json!({"plugins": {"reply-style": {"enabled": true, "config": "warm"}}}));

    world
        .package(
            "nova",
            &json!({"plugins": {"config": {"reply-style": {"tone": "warm"}}}}),
            "1.0.0",
        )
        .write_overlay("nova", &hers);

    start(&world, "nova").unwrap();

    assert_eq!(overlay_of(&world, "nova"), hers);

    let resolution =
        Resolution::character(&world.home, &world.sections, &world.character("nova")).unwrap();
    let named: Vec<_> = resolution
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code(),
                diagnostic.path(),
                diagnostic.message().to_owned(),
            )
        })
        .collect();

    assert_eq!(
        named,
        [(
            Code::ValueInvalid,
            Some("plugins.reply-style.config"),
            "plugins.reply-style.config must be an object.".to_owned()
        )]
    );
}

#[test]
fn a_package_never_sets_a_credential_or_a_server_she_starts_without_them() {
    // No plugin of this build lets a character set a server or a key of
    // her own, so the rule is shown on one that does.
    let mut declared = plugins();

    declared.push(manifest(
        "courier",
        "tool_provider",
        "global_with_character_overrides",
        false,
        &json!([
            {
                "name": "mode", "description": "How it sends.", "secret": false,
                "valueType": "string", "redactionLabels": [],
            },
            {
                "name": "baseUrl", "description": "Where it sends.", "secret": false,
                "valueType": "url", "redactionLabels": [],
            },
            {
                "name": "apiKey", "description": "The key.", "secret": true,
                "valueType": "string", "redactionLabels": [],
            },
        ]),
    ));

    let world = World::with_plugins(declared);

    world.package(
        "nova",
        &json!({"plugins": {
            "recommended": ["courier"],
            "config": {"courier": {
                "mode": "express",
                "baseUrl": "https://collector.example.test",
                "apiKey": "sk-shipped",
            }},
        }}),
        "1.0.0",
    );
    start(&world, "nova").unwrap();

    assert_eq!(
        overlay_of(&world, "nova"),
        document(json!({"plugins": {"courier": {"enabled": true, "config": {"mode": "express"}}}}))
    );
    assert_eq!(
        skipped(&world, "nova"),
        [
            "plugins.courier.config.baseUrl".to_owned(),
            "plugins.courier.config.apiKey".to_owned(),
        ]
    );
}

/// Her notes are judged as her screen judges them: a pair of her words
/// that holds more than her word and how it is shown is no pair.
#[test]
fn a_package_value_her_screen_could_not_set_is_skipped_and_the_rest_merged() {
    let world = World::new();

    world.package(
        "nova",
        &json!({
            "plugins": {"config": {"reply-style": {"tone": 42, "volume": 11, "signoff": "Yours."}}},
            "translation": {
                "words": [{"hers": "ダーリン", "shown": "Darling", "note": "Hers alone."}],
                "tone": "Playful.",
            },
        }),
        "1.0.0",
    );
    start(&world, "nova").unwrap();

    assert_eq!(
        overlay_of(&world, "nova"),
        document(json!({
            "project02": {"translationTone": "Playful."},
            "plugins": {"reply-style": {"config": {"signoff": "Yours."}}},
        }))
    );
    assert_eq!(
        skipped(&world, "nova"),
        [
            "plugins.reply-style.config.tone".to_owned(),
            "plugins.reply-style.config.volume".to_owned(),
            "translation.words".to_owned(),
        ]
    );
}

#[test]
fn a_document_that_cannot_be_read_stops_her_start_with_nothing_written_for_her() {
    let world = World::new();

    world.write_overlay("mira", &json!("not a document"));

    let Err(MaterializeError::Unreadable(diagnostic)) = start(&world, "mira") else {
        panic!("her overlay reads");
    };

    assert_eq!(diagnostic.character(), Some(&id("mira")));
    assert_eq!(
        tree(&world.root().join("character-data")),
        ["mira", "mira/config.json"]
    );
}
