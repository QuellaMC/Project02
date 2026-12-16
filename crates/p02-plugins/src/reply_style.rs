//! The reply-style package: how she writes, as her own settings choose
//! it. Before each turn it tells the character the tone to speak in and,
//! when one is set, the signoff to end with.

use std::sync::Arc;

use async_trait::async_trait;
use p02_contracts::{
    BeforeRoleModelCallOutput, ContextItem, ContextItemKind, EvidenceKind, EvidenceNote,
    EvidenceStatus, FactoryInput, HookContext, PluginError, RuntimePlugin, text,
};
use p02_shared::Identifier;

#[expect(
    clippy::unnecessary_wraps,
    reason = "a factory's signature is the contract's, whether or not it can fail"
)]
pub(crate) fn create(input: &FactoryInput<'_>) -> Result<Arc<dyn RuntimePlugin>, PluginError> {
    let config = input.config();
    let tone = text(config.value("tone")).expect("tone has a default in its manifest");
    let signoff = text(config.value("signoff"))
        .map(|signoff| format!(" End everything you say with the exact signoff \"{signoff}\"."))
        .unwrap_or_default();

    Ok(Arc::new(ReplyStylePlugin {
        style: format!("Your speaking style right now: speak in a {tone} tone.{signoff}"),
    }))
}

#[derive(Debug)]
struct ReplyStylePlugin {
    style: String,
}

#[async_trait]
impl RuntimePlugin for ReplyStylePlugin {
    async fn before_role_model_call(
        &self,
        _context: &HookContext,
    ) -> Result<BeforeRoleModelCallOutput, PluginError> {
        let style = Identifier::new("style")
            .map_err(|error| PluginError::with_source("the style note needs an id", error))?;

        Ok(BeforeRoleModelCallOutput {
            context_items: vec![ContextItem::new(
                style,
                ContextItemKind::RuntimeNote,
                self.style.clone(),
            )],
            curated_sections: Vec::new(),
            evidence: vec![EvidenceNote::new(
                EvidenceKind::BeforeRoleModelCall,
                EvidenceStatus::Accepted,
                "Provided her reply style.",
            )],
        })
    }
}
