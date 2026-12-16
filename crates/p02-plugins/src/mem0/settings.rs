//! What the plugin's settings make of it: whose memories, and the backend
//! that keeps them; or the sentence naming what to fill in, in the words
//! of the settings page, which never repeats a value.

use p02_contracts::{ResolvedConfig, text};
use p02_memory::{Endpoint, OPENAI_BASE_URL, Settings};
use p02_shared::{BASE_URL_RULE, BaseUrl};

use super::backend::Backend;
use super::embedded::Embedded;
use super::rest::{Dialect, Rest};

/// The hosted platform, which an unset `baseUrl` means for it.
const PLATFORM_BASE_URL: &str = "https://api.mem0.ai";

/// Whose memories the plugin keeps, and where.
#[derive(Debug)]
pub(super) struct Setup {
    pub(super) user: String,
    pub(super) backend: Backend,
}

/// The plugin's setup, or why the settings leave it without one.
pub(super) fn configured(config: &ResolvedConfig) -> Result<Setup, String> {
    let user = text(config.value("userId"))
        .expect("userId has a default in its manifest")
        .to_owned();
    let backend = match text(config.value("backend")) {
        Some("server") => server(config)?,
        Some("oss") => embedded(config)?,
        _ => platform(config)?,
    };

    Ok(Setup { user, backend })
}

/// The address `field` holds, which the settings page calls `named`.
fn base_url(config: &ResolvedConfig, field: &str, named: &str) -> Result<Option<BaseUrl>, String> {
    text(config.value(field))
        .map(|text| {
            BaseUrl::parse(text)
                .map_err(|_| format!("Long-Term Memory's {named} must be {BASE_URL_RULE}."))
        })
        .transpose()
}

fn platform(config: &ResolvedConfig) -> Result<Backend, String> {
    let key = text(config.value("apiKey")).ok_or("Long-Term Memory needs an API key.")?;
    let base = match base_url(config, "baseUrl", "server address")? {
        Some(base) => base,
        None => BaseUrl::parse(PLATFORM_BASE_URL).expect("the platform's address is a base URL"),
    };

    rest(Dialect::Platform, base, Some(key))
}

fn server(config: &ResolvedConfig) -> Result<Backend, String> {
    let base = base_url(config, "baseUrl", "server address")?
        .ok_or("Long-Term Memory needs a server address.")?;

    rest(Dialect::Server, base, text(config.value("apiKey")))
}

fn rest(dialect: Dialect, base: BaseUrl, key: Option<&str>) -> Result<Backend, String> {
    Rest::new(dialect, base, key)
        .map(Backend::Rest)
        .map_err(|_| unsendable("API key"))
}

/// Both endpoints speak the OpenAI wire. Every rule runs on the effective
/// endpoints, an unset one resolved to the OpenAI cloud, so spelling out a
/// default behaves as leaving it unset: the embedder takes the extraction
/// endpoint unless given its own, and the extraction key only while the
/// two are one endpoint, since a key travels with its endpoint. The cloud
/// is the one endpoint that requires a key.
fn embedded(config: &ResolvedConfig) -> Result<Backend, String> {
    let cloud = BaseUrl::parse(OPENAI_BASE_URL).expect("the OpenAI address is a base URL");
    let model_base = base_url(config, "ossLlmBaseUrl", "server for Remembering")?;
    let embedder_base = base_url(config, "ossEmbedderBaseUrl", "server for Searching")?;
    let model_base = model_base.unwrap_or_else(|| cloud.clone());
    let embedder_base = embedder_base.unwrap_or_else(|| model_base.clone());
    let model_key = text(config.value("ossLlmApiKey"));
    let embedder_key = text(config.value("ossEmbedderApiKey"))
        .or(model_key.filter(|_| embedder_base == model_base));

    if model_base == cloud && model_key.is_none() {
        return Err(
            "Long-Term Memory needs an API key for Remembering, or a server for it such as \
             Ollama."
                .to_owned(),
        );
    }

    if embedder_base == cloud && embedder_key.is_none() {
        return Err("Long-Term Memory needs an API key for Searching.".to_owned());
    }

    let model = Endpoint::new(
        model_base,
        model_key,
        text(config.value("ossLlmModel")).expect("ossLlmModel has a default in its manifest"),
    )
    .map_err(|_| unsendable("API key for Remembering"))?;
    let embedder = Endpoint::new(
        embedder_base,
        embedder_key,
        text(config.value("ossEmbedderModel"))
            .expect("ossEmbedderModel has a default in its manifest"),
    )
    .map_err(|_| unsendable("API key for Searching"))?;

    Ok(Backend::Embedded(Box::new(Embedded::new(Settings {
        model,
        embedder,
    }))))
}

/// The sentence for a key, which the settings page calls `named`, that no
/// request can carry.
fn unsendable(named: &str) -> String {
    format!("Long-Term Memory's {named} holds characters that cannot be sent; paste it again.")
}
