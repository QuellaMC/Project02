//! `storage`: what a script keeps under its keys, as its host's global
//! reads and changes it.

use std::rc::Rc;

use rquickjs::{Ctx, Object, Value};

use crate::host::{Host, argument, named, object, to_script};

const GET: &str = "storage.get takes a key, which is text";
const SET: &str = "storage.set takes a key, which is text, and a value JSON can hold";
const REMOVE: &str = "storage.remove takes a key, which is text";

/// `storage`: an object of `host`'s functions that read what its script
/// keeps under its keys, and change it unless the call only reads.
///
/// # Errors
///
/// The engine's, when it cannot make it.
pub fn storage<'js, H: Host>(host: &Rc<H>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
    object(
        host,
        ctx,
        &[
            ("get", get::<H>),
            ("set", set::<H>),
            ("remove", remove::<H>),
        ],
    )
}

fn get<'js, H: Host>(
    host: &H,
    ctx: &Ctx<'js>,
    arguments: &[Value<'js>],
) -> rquickjs::Result<Value<'js>> {
    let key: String = argument(ctx, arguments.first(), named::<H>(GET))?;
    let value = host.storage().get(&key).cloned();

    to_script(ctx, &value)
}

fn set<'js, H: Host>(
    host: &H,
    ctx: &Ctx<'js>,
    arguments: &[Value<'js>],
) -> rquickjs::Result<Value<'js>> {
    host.writes(ctx, named::<H>("storage.set"))?;

    let key: String = argument(ctx, arguments.first(), named::<H>(SET))?;
    let value: serde_json::Value = argument(ctx, arguments.get(1), named::<H>(SET))?;

    host.storage().insert(key, value);
    Ok(Value::new_undefined(ctx.clone()))
}

fn remove<'js, H: Host>(
    host: &H,
    ctx: &Ctx<'js>,
    arguments: &[Value<'js>],
) -> rquickjs::Result<Value<'js>> {
    host.writes(ctx, named::<H>("storage.remove"))?;

    let key: String = argument(ctx, arguments.first(), named::<H>(REMOVE))?;

    host.storage().remove(&key);
    Ok(Value::new_undefined(ctx.clone()))
}
