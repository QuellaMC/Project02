//! The world: what of her world's lore comes to her mind before a model
//! call of hers.

use std::sync::Arc;

use p02_contracts::{ContextItemKind, PluginContextItem, TurnText};
use p02_core::VisibleText;
use p02_plugins::{BeforeCallOutcome, PreparedContext, Turn};
use p02_world::{Passage, WorldDefinition};
use serde_json::{Map, json};

use crate::home::bundled;
use crate::storage::{Files, Storage};
use crate::support::{Alone, builder, turn};

/// A turn of Mira's whose line of the person's is `line`, none in a moment
/// of her own.
fn saying(line: Option<&str>) -> Turn {
    turn().with_text(TurnText {
        current_user_message: line.map(|line| VisibleText::normalize(line).unwrap()),
        recent_visible_message_ids: Vec::new(),
    })
}

fn prepared(outcome: BeforeCallOutcome) -> PreparedContext {
    match outcome {
        BeforeCallOutcome::Prepared(prepared) => prepared,
        BeforeCallOutcome::Rejected(rejection) => panic!("the turn was rejected: {rejection:?}"),
    }
}

/// What came back to her as her own memories, each by its id with its
/// text, and what her world's record of the call says.
fn came_to_mind(prepared: &PreparedContext) -> (Vec<(&str, &str)>, &str) {
    let memories = prepared
        .context_items
        .iter()
        .map(PluginContextItem::item)
        .filter(|item| item.kind() == ContextItemKind::Memory)
        .map(|item| (item.id().as_str(), item.text()))
        .collect();
    let record = prepared
        .evidence
        .iter()
        .find(|record| record.plugin_id().as_str() == "world")
        .unwrap();

    (memories, record.summary())
}

#[tokio::test]
async fn her_worlds_lore_comes_to_mind_for_a_line_of_the_persons_and_none_in_moments_of_her_own() {
    let lore = [
        ("bell", "# The Bell\nbell\n\nThe hour bell at the top lock."),
        (
            "heron",
            "# The Heron\nheron, packet barge\n\nThe packet barge.\n\nShe comes on Thursdays.",
        ),
        ("lock", "# The Lock\nlock\n\nThe fourth of seven."),
    ]
    .map(|(name, file)| Passage::made(name, file).unwrap());
    let world = WorldDefinition::from_value(&json!({
        "id": "the-canal",
        "name": "The Canal",
        "places": [{"id": "quay", "name": "The Quay"}],
    }))
    .unwrap()
    .with_lore(lore.to_vec());
    let (manifest, _, factory) = bundled("world");
    let host = builder(Storage::new())
        .world(
            Some(world),
            None,
            Arc::new(Files::default()),
            Arc::new(Alone),
        )
        .plugin(manifest.clone(), Map::new(), *factory)
        .activate()
        .unwrap();

    let written = prepared(
        host.before_role_model_call(&saying(Some(
            "The bell rang as the Heron came through the lock.",
        )))
        .await,
    );
    let alone = prepared(host.before_role_model_call(&saying(None)).await);

    assert_eq!(
        came_to_mind(&written),
        (
            vec![
                ("lore.bell", "The hour bell at the top lock."),
                ("lore.heron", "The packet barge.\n\nShe comes on Thursdays."),
                ("lore.lock", "The fourth of seven."),
            ],
            "Told her where she is in her world. The Bell, The Heron and The Lock came to her \
             mind."
        )
    );
    assert_eq!(
        came_to_mind(&alone),
        (Vec::new(), "Told her where she is in her world.")
    );
}
