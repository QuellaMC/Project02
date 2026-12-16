use std::cell::RefMut;
use std::fmt::{self, Display};
use std::rc::Rc;

use rquickjs::function::Rest;
use rquickjs::{Ctx, Exception, Function, Object, Value};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Map;

use crate::time::Now;

pub trait Host: 'static {
    const NAME: &'static str;
    const MODULE: &'static str;

    fn global<'js>(self: &Rc<Self>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>>;

    /// A copy, which the call's caller saves or drops.
    fn storage(&self) -> RefMut<'_, Map<String, serde_json::Value>>;

    fn now(&self) -> &Now;

    fn only_reads(&self) -> Option<&'static str>;

    fn ended(&self) -> bool {
        false
    }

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

pub type Method<H> = for<'js> fn(&H, &Ctx<'js>, &[Value<'js>]) -> rquickjs::Result<Value<'js>>;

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

pub(crate) fn named<H: Host>(words: &str) -> impl Display {
    fmt::from_fn(move |formatter| write!(formatter, "{}.{words}", H::NAME))
}

pub fn to_script<'js>(ctx: &Ctx<'js>, value: &impl Serialize) -> rquickjs::Result<Value<'js>> {
    ctx.json_parse(serde_json::to_string(value).expect("a host's own values are JSON"))
}
