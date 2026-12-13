//! What a host is made from: the one global a script reaches beside the
//! language, an object of the host's functions, which read their arguments
//! strictly and hand the script plain values.

use std::cell::RefMut;
use std::fmt::{self, Display};
use std::rc::Rc;

use rquickjs::function::Rest;
use rquickjs::{Ctx, Exception, Function, Object, Value};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Map;

use crate::time::Now;

/// The one thing a script reaches beside the language, for one call: a
/// global whose functions work on what the script keeps under its keys and
/// on the time the call is given, the box's `storage` and `time` among
/// them. A host may end the run.
pub trait Host: 'static {
    /// The name the script reaches the global by, which the refusals of
    /// its functions begin with: `phone`.
    const NAME: &'static str;
    /// The name the script's module goes by, as the places in its errors
    /// say it: `app.js`.
    const MODULE: &'static str;

    /// The global: an object of the host's functions, as [`object`] makes
    /// them.
    ///
    /// # Errors
    ///
    /// The engine's, when it cannot make it.
    fn global<'js>(self: &Rc<Self>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>>;

    /// What the script keeps under its keys: a copy, which the call's
    /// caller saves or drops.
    fn storage(&self) -> RefMut<'_, Map<String, serde_json::Value>>;

    /// The time the call is given.
    fn now(&self) -> &Now;

    /// Why the call only reads, as the refusal of a function that writes
    /// says it: `a screen only reads`; none when the call may change what
    /// the script keeps.
    fn only_reads(&self) -> Option<&'static str>;

    /// Whether the host ended the run: from then on, it stops at once.
    fn ended(&self) -> bool {
        false
    }

    /// Refuses `function` when the call only reads.
    ///
    /// # Errors
    ///
    /// A `TypeError` that says why, when the call only reads.
    fn writes(&self, ctx: &Ctx<'_>, function: impl Display) -> rquickjs::Result<()> {
        match self.only_reads() {
            None => Ok(()),
            Some(why) => Err(Exception::throw_type(
                ctx,
                &format!("{function} changes nothing here: {why}"),
            )),
        }
    }
}

/// A function of a host's global, given the arguments it was called with.
pub type Method<H> = for<'js> fn(&H, &Ctx<'js>, &[Value<'js>]) -> rquickjs::Result<Value<'js>>;

/// An object whose functions are `methods` of `host`.
///
/// # Errors
///
/// The engine's, when it cannot make it.
pub fn object<'js, H: Host>(
    host: &Rc<H>,
    ctx: &Ctx<'js>,
    methods: &[(&str, Method<H>)],
) -> rquickjs::Result<Object<'js>> {
    let object = Object::new(ctx.clone())?;

    for &(name, method) in methods {
        let host = Rc::clone(host);
        let function = Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, arguments: Rest<Value<'js>>| method(&host, &ctx, &arguments.0),
        )?;

        object.set(name, function)?;
    }

    Ok(object)
}

/// The argument as `T` reads it from JSON, an absent or undefined one as
/// `null`.
///
/// # Errors
///
/// One JSON cannot hold, or `T` does not take, is refused with a
/// `TypeError` saying `takes`, what the function takes; and the engine's,
/// when it fails.
pub fn argument<'js, T: DeserializeOwned>(
    ctx: &Ctx<'js>,
    value: Option<&Value<'js>>,
    takes: impl Display,
) -> rquickjs::Result<T> {
    let text = match value {
        Some(value) if !value.is_undefined() => ctx
            .json_stringify(value.clone())?
            .map(|text| text.to_string())
            .transpose()?,
        _ => Some("null".to_owned()),
    };

    text.and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| Exception::throw_type(ctx, &takes.to_string()))
}

/// `words` as a refusal of `H`'s functions says them: after its name.
pub(crate) fn named<H: Host>(words: &str) -> impl Display {
    fmt::from_fn(move |formatter| write!(formatter, "{}.{words}", H::NAME))
}

/// `value` as the script meets it.
///
/// # Errors
///
/// The engine's, when it fails.
///
/// # Panics
///
/// When `value` does not serialize, which a host's own values always do:
/// only a map with keys that are not text, or a `Serialize` that fails by
/// itself, could.
pub fn to_script<'js>(ctx: &Ctx<'js>, value: &impl Serialize) -> rquickjs::Result<Value<'js>> {
    ctx.json_parse(serde_json::to_string(value).expect("a host's own values are JSON"))
}
