use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::context::intrinsic::{
    Date, Eval, Json, MapSet, Promise, Proxy, RegExp, TypedArrays, WeakRef,
};
use rquickjs::{
    Array, Coerced, Context, Ctx, FromJs, Function, Module, Object, Runtime, Type, Value,
};

use crate::host::Host;

const TIME_LIMIT: Duration = Duration::from_secs(1);
const MEMORY_LIMIT: usize = 16 * 1024 * 1024;
const STACK_LIMIT: usize = 256 * 1024;
/// As deep as JSON text is read.
const MANIFEST_DEPTH: usize = 128;

type Language = (
    Date,
    Eval,
    RegExp,
    Json,
    Proxy,
    MapSet,
    TypedArrays,
    Promise,
    WeakRef,
);

pub type Answer = Result<serde_json::Value, String>;

#[derive(Debug)]
pub enum Failure {
    Refused(String),
    Threw(String),
    TookTooLong,
    OutOfMemory,
}

#[derive(Debug)]
pub struct Exports {
    pub manifest: Option<Result<serde_json::Value, String>>,
    pub functions: Vec<String>,
}

enum Stop {
    Engine(rquickjs::Error),
    Unsettled,
}

impl From<rquickjs::Error> for Stop {
    fn from(error: rquickjs::Error) -> Self {
        Self::Engine(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(words) => write!(formatter, "it threw Error: {words}"),
            Self::Threw(thrown) => write!(formatter, "it threw {thrown}"),
            Self::TookTooLong => formatter.write_str("it took too long and was stopped"),
            Self::OutOfMemory => formatter.write_str("it ran out of memory and was stopped"),
        }
    }
}

pub fn exports<H: Host>(script: &str, host: &Rc<H>) -> Result<Exports, Failure> {
    run(script, host, |ctx, exports, _| {
        let manifest: Value<'_> = exports.get("manifest")?;
        let mut functions = Vec::new();

        for name in exports.keys::<String>() {
            let name = name?;

            if exports.get::<_, Value<'_>>(name.as_str())?.is_function() {
                functions.push(name);
            }
        }

        Ok(Exports {
            manifest: if manifest.is_undefined() {
                None
            } else {
                Some(
                    plain(ctx, &manifest, MANIFEST_DEPTH)?
                        .map_err(|place| format!("manifest{place}")),
                )
            },
            functions,
        })
    })
}

fn plain<'js>(
    ctx: &Ctx<'js>,
    value: &Value<'js>,
    depth: usize,
) -> rquickjs::Result<Result<serde_json::Value, String>> {
    let plain = match value.type_of() {
        Type::Null => serde_json::Value::Null,
        Type::Bool => serde_json::Value::Bool(value.get()?),
        Type::Int => serde_json::Value::from(value.get::<i32>()?),
        Type::Float => match serde_json::Number::from_f64(value.get()?) {
            Some(number) => serde_json::Value::Number(number),
            None => return Ok(Err(String::new())),
        },
        Type::String => serde_json::Value::String(value.get()?),
        Type::Array if depth > 0 => {
            let mut items = Vec::new();

            for (index, item) in value.get::<Array<'js>>()?.iter().enumerate() {
                match plain(ctx, &item?, depth - 1)? {
                    Ok(item) => items.push(item),
                    Err(place) => return Ok(Err(format!("[{index}]{place}"))),
                }
            }

            serde_json::Value::Array(items)
        }
        Type::Object if depth > 0 => {
            let object: Object<'js> = value.get()?;

            if !is_plain(ctx, &object)? {
                return Ok(Err(String::new()));
            }

            let mut members = serde_json::Map::new();

            for member in object.props::<String, Value<'js>>() {
                let (key, member) = member?;

                match plain(ctx, &member, depth - 1)? {
                    Ok(member) => members.insert(key, member),
                    Err(place) => return Ok(Err(format!(".{key}{place}"))),
                };
            }

            serde_json::Value::Object(members)
        }
        _ => return Ok(Err(String::new())),
    };

    Ok(Ok(plain))
}

fn is_plain<'js>(ctx: &Ctx<'js>, object: &Object<'js>) -> rquickjs::Result<bool> {
    Ok(match object.get_prototype() {
        None => true,
        Some(prototype) => Some(prototype) == Object::new(ctx.clone())?.get_prototype(),
    })
}

pub fn call<H: Host>(
    script: &str,
    host: &Rc<H>,
    function: &str,
    argument: &serde_json::Value,
) -> Result<Answer, Failure> {
    run(script, host, |ctx, exports, deadline| {
        let function: Function<'_> = exports.get(function)?;
        let argument = ctx.json_parse(argument.to_string())?;
        let answer = settled(ctx, function.call((argument,))?, deadline, host.as_ref())?;

        if answer.is_undefined() {
            return Ok(Ok(serde_json::Value::Null));
        }

        let Some(text) = ctx.json_stringify(answer)? else {
            return Ok(Err("it is not JSON".to_owned()));
        };

        Ok(serde_json::from_str(&text.to_string()?).map_err(|problem| problem.to_string()))
    })
}

fn run<H: Host, T, F>(script: &str, host: &Rc<H>, work: F) -> Result<T, Failure>
where
    F: for<'js> FnOnce(&Ctx<'js>, &Object<'js>, Instant) -> Result<T, Stop>,
{
    let deadline = Instant::now() + TIME_LIMIT;
    let runtime = Runtime::new().map_err(|_| Failure::OutOfMemory)?;
    let stopped = Rc::new(Cell::new(false));
    let watching = Rc::clone(&stopped);
    let ending = Rc::clone(host);

    runtime.set_memory_limit(MEMORY_LIMIT);
    runtime.set_max_stack_size(STACK_LIMIT);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let past = Instant::now() >= deadline;

        if past {
            watching.set(true);
        }

        past || ending.ended()
    })));

    let context = Context::custom::<Language>(&runtime).map_err(|_| Failure::OutOfMemory)?;

    context.with(|ctx| {
        let outcome = (|| {
            ctx.globals().set(H::NAME, host.global(&ctx)?)?;

            let (module, evaluated) = Module::declare(ctx.clone(), H::MODULE, script)?.eval()?;

            settled(&ctx, evaluated.into_value(), deadline, host.as_ref())?;
            work(&ctx, &module.namespace()?, deadline)
        })();

        match outcome {
            _ if stopped.get() => Err(Failure::TookTooLong),
            Ok(done) => Ok(done),
            Err(stop) => Err(failure(&ctx, stop)),
        }
    })
}

fn settled<'js>(
    ctx: &Ctx<'js>,
    value: Value<'js>,
    deadline: Instant,
    host: &impl Host,
) -> Result<Value<'js>, Stop> {
    let Some(promise) = value.as_promise() else {
        return Ok(value);
    };

    loop {
        if let Some(result) = promise.result::<Value<'js>>() {
            return Ok(result?);
        }
        if Instant::now() >= deadline || host.ended() || !ctx.execute_pending_job() {
            return Err(Stop::Unsettled);
        }
    }
}

fn failure(ctx: &Ctx<'_>, stop: Stop) -> Failure {
    match stop {
        Stop::Engine(rquickjs::Error::Exception) => thrown(ctx, ctx.catch()),
        Stop::Engine(rquickjs::Error::Allocation) => Failure::OutOfMemory,
        Stop::Engine(error) => Failure::Threw(error.to_string()),
        Stop::Unsettled => Failure::TookTooLong,
    }
}

/// Out of memory, QuickJS throws its own error, or `null` when it has no
/// memory left to make that error.
fn thrown<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> Failure {
    if value.is_null() {
        return Failure::OutOfMemory;
    }
    if let Some(words) = refusal(&value) {
        return Failure::Refused(words);
    }

    match Coerced::<String>::from_js(ctx, value) {
        Ok(Coerced(text)) if text == "InternalError: out of memory" => Failure::OutOfMemory,
        Ok(Coerced(text)) => Failure::Threw(text),
        Err(_) => Failure::Threw("a value that has no text".to_owned()),
    }
}

fn refusal(value: &Value<'_>) -> Option<String> {
    let error = value.as_object().filter(|_| value.is_error())?;
    let name: String = error.get("name").ok()?;
    let words: String = error.get("message").ok()?;

    (name == "Error" && !words.trim().is_empty()).then_some(words)
}
