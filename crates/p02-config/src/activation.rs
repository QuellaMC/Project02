use p02_characters::CharacterDefinition;
use p02_wire::{Code, Diagnostic, Namespace};
use p02_world::WORLD_PLUGIN;

use crate::resolve::{Section, Status};
use crate::world::LivesIn;

pub(crate) fn expected(
    character: &CharacterDefinition,
    resolved: &[Section<'_>],
) -> Vec<Diagnostic> {
    character
        .expected_plugins()
        .into_iter()
        .filter_map(|plugin| {
            let status = resolved
                .iter()
                .find(|section| {
                    section.declared.namespace() == Namespace::Plugins
                        && section.declared.id() == &plugin
                })
                .map(|section| section.status);
            let why = match status {
                None => "which this build does not have",
                Some(Status::Active(_) | Status::NotSetUp) => return None,
                Some(Status::Blocked) => "which her settings block",
                Some(Status::Disabled(_)) => "which her settings switch off",
            };

            Some(
                Diagnostic::warning(
                    Code::PluginNotRunning,
                    format!(
                        "Character \"{}\" expects plugin \"{plugin}\", {why}.",
                        character.profile.id
                    ),
                )
                .at(format!("plugins.{plugin}"))
                .in_section(Namespace::Plugins, plugin.as_str()),
            )
        })
        .collect()
}

pub(crate) fn worldless(
    lives_in: Option<&LivesIn>,
    resolved: &mut [Section<'_>],
) -> Option<Diagnostic> {
    let section = resolved.iter_mut().find(|section| {
        section.declared.namespace() == Namespace::Plugins
            && section.declared.id().as_str() == WORLD_PLUGIN
    })?;

    let here = lives_in.is_some_and(|lives_in| lives_in.here.is_some());

    if here || !matches!(section.status, Status::Active(_)) {
        return None;
    }

    let declared = section.declared;
    let without = declared.display_name();

    section.status = Status::Disabled("no_world");
    Some(
        Diagnostic::warning(
            Code::PluginNotRunning,
            match lives_in {
                None => {
                    format!("Her package brings no world, so she is running without {without}.")
                }
                Some(lives_in) => format!(
                    "Her world \"{}\" is not here, so she is running without {without}. Add her \
                     again from a character file that brings it, or give her another world to \
                     live in.",
                    lives_in.id
                ),
            },
        )
        .at(declared.path())
        .in_section(declared.namespace(), declared.id().as_str()),
    )
}

pub(crate) fn not_set_up(resolved: &[Section<'_>]) -> Vec<Diagnostic> {
    resolved
        .iter()
        .filter(|section| section.status == Status::NotSetUp)
        .map(|section| {
            let declared = section.declared;

            Diagnostic::warning(
                Code::PluginNotRunning,
                format!(
                    "{} is not set up yet, so she is running without it.",
                    declared.display_name()
                ),
            )
            .at(declared.path())
            .in_section(declared.namespace(), declared.id().as_str())
        })
        .collect()
}
