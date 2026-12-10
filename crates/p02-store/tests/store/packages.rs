//! A character's package as a person adds, updates and removes her: her
//! package's files written whole, and removed with her folder unless it
//! holds something of the person's.

use std::collections::BTreeMap;
use std::io::{Cursor, Write as _};
use std::time::Duration;

use p02_characters::OfferedPackage;
use p02_store::{HeldPackage, Home};
use serde_json::json;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::layout::snapshot;
use crate::support::{World, id};

/// Her package as a file holds it: her descriptor of `version`, and
/// `files` beside it in her folder, zipped.
fn offered(version: &str, files: &[(&str, &str)]) -> OfferedPackage {
    let descriptor = json!({
        "format": "project02.character.v1",
        "identity": {"id": "nova", "displayName": "Nova"},
        "meta": {"version": version},
    })
    .to_string();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));

    for (name, text) in files
        .iter()
        .chain([&("project02.character.json", &*descriptor)])
    {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }

    OfferedPackage::read(&zip.finish().unwrap().into_inner()).unwrap()
}

fn write(home: &Home, package: &OfferedPackage) {
    home.with_package(&id("nova"), Duration::from_secs(1), |held| {
        held.write(package)
    })
    .unwrap()
    .unwrap();
}

/// What is in `characters/`, each file by its path there.
fn characters(home: &Home) -> BTreeMap<String, String> {
    snapshot(&home.root().join("characters"))
}

/// An update leaves nothing of the package before it: not a description
/// file the new one lacks, nor a portrait of another kind, which would be
/// hers before the new one.
#[test]
fn writing_a_package_replaces_the_one_there_whole() {
    let (_directory, home) = World::empty();

    home.ensure().unwrap();
    write(
        &home,
        &offered(
            "1.0.0",
            &[
                ("description/01-the-sea.md", "The sea."),
                ("description/02-the-lighthouse.md", "The lighthouse."),
                ("portrait.png", "png"),
            ],
        ),
    );
    std::fs::write(home.root().join("characters/nova/notes.txt"), "mine").unwrap();
    write(
        &home,
        &offered(
            "2.0.0",
            &[
                ("description/01-the-sea.md", "The sea, again."),
                ("portrait.webp", "webp"),
            ],
        ),
    );

    let left = characters(&home);

    assert_eq!(
        left.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "nova/description/01-the-sea.md",
            "nova/notes.txt",
            "nova/portrait.webp",
            "nova/project02.character.json",
        ]
    );
    assert_eq!(left["nova/description/01-the-sea.md"], "The sea, again.");
    assert!(left["nova/project02.character.json"].contains("2.0.0"));
}

/// Finder's metadata and the temporary a writer that died left are no part
/// of a package, and keep nothing behind; any other file in her folder is
/// the person's, and stays.
#[test]
fn a_removal_takes_her_folder_unless_it_holds_something_of_the_persons() {
    for (extra, kept) in [
        (".DS_Store", false),
        (
            ".project02.character.json.0b2f7a8e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.tmp",
            false,
        ),
        ("notes.txt", true),
    ] {
        let (_directory, home) = World::empty();

        home.ensure().unwrap();
        write(
            &home,
            &offered(
                "1.0.0",
                &[
                    ("description/01-the-sea.md", "The sea."),
                    ("portrait.png", "png"),
                ],
            ),
        );
        std::fs::write(
            home.root().join("characters/nova/description/.DS_Store"),
            "x",
        )
        .unwrap();
        std::fs::write(home.root().join("characters/nova").join(extra), "x").unwrap();
        home.with_package(&id("nova"), Duration::from_secs(1), HeldPackage::remove)
            .unwrap()
            .unwrap();

        let left = characters(&home);

        if kept {
            assert_eq!(
                left.into_iter().collect::<Vec<_>>(),
                [(format!("nova/{extra}"), "x".to_owned())]
            );
        } else {
            assert!(left.is_empty(), "{extra}: {left:?}");
        }
    }
}
