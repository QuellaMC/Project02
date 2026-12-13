//! The `phone` a script reaches, the one thing it has beside the language:
//! its own app's storage and rings, the time, all from the call it runs
//! in, and, in an action, the internet and a model through the call's
//! caller.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use p02_box::{Host as _, Now, argument, object, to_script};
use p02_core::Timestamp;
use rquickjs::{Ctx, Exception, Object, Value};
use serde::Deserialize;
use serde_json::Map;

use crate::ai::{ASK, Posed, Question, UNASKED};
use crate::data::{Kept, Ring};
use crate::exchange::{Ask, Asking, End, Exchange};
use crate::net::{FETCH, Fetch, OFFLINE, Requested};

const SET_RING: &str = "phone.rings.set takes {id, at, title, body}: an id that is not blank, \
                        at in whole milliseconds since the epoch, a title of one line that is \
                        not blank, of 40 characters at most, and, if it has one, a body of one \
                        line of 120 characters at most";
/// What a ring's title holds: what a notification's title shows.
const TITLE_LIMIT: usize = 40;
/// What a ring's body holds: a line or two of a notification.
const BODY_LIMIT: usize = 120;
const UNWAKING: &str = "phone.rings.set sets no ring here: an app must say it wakes her, with \
                        wakes: true in its manifest, to set a ring";
const CANCEL_RING: &str = "phone.rings.cancel takes the id of a ring, which is text";

/// What a call may change of what its app keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    /// Nothing: a screen, or the app's first run when it is made.
    ReadOnly,
    /// Its storage, its rings cancelled, and its rings set when it says it
    /// wakes her.
    ReadWrite { wakes: bool },
}

/// What one call's `phone` works on: a copy of what its app keeps, which
/// the call's caller saves or drops, the moment of the call, whether the
/// call may change the copy, and, for a run of an action, what it asks the
/// call's caller with; any other call asks nothing.
#[derive(Debug)]
pub(crate) struct Host {
    kept: RefCell<Kept>,
    now: Now,
    access: Access,
    asking: Option<Asking>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RingArgument {
    id: String,
    at: i64,
    title: String,
    body: Option<String>,
}

impl Host {
    pub(crate) fn new(kept: Kept, now: Now, access: Access, asking: Option<Asking>) -> Rc<Self> {
        Rc::new(Self {
            kept: RefCell::new(kept),
            now,
            access,
            asking,
        })
    }

    /// What the call leaves its app keeping.
    pub(crate) fn kept(&self) -> Kept {
        self.kept.borrow().clone()
    }

    /// How the run ended at an ask, taken once it is over; none when it
    /// did not.
    pub(crate) fn end(&self) -> Option<End> {
        self.asking.as_ref().and_then(Asking::end)
    }

    fn set_ring<'js>(
        &self,
        ctx: &Ctx<'js>,
        arguments: &[Value<'js>],
    ) -> rquickjs::Result<Value<'js>> {
        self.writes(ctx, "phone.rings.set")?;

        if self.access == (Access::ReadWrite { wakes: false }) {
            return Err(Exception::throw_type(ctx, UNWAKING));
        }

        let RingArgument {
            id,
            at,
            title,
            body,
        } = argument(ctx, arguments.first(), SET_RING)?;
        let at = Timestamp::from_unix_millis(at)
            .filter(|_| {
                !id.trim().is_empty()
                    && !title.trim().is_empty()
                    && one_line(&title, TITLE_LIMIT)
                    && body
                        .as_deref()
                        .is_none_or(|body| one_line(body, BODY_LIMIT))
            })
            .ok_or_else(|| Exception::throw_type(ctx, SET_RING))?;

        self.kept
            .borrow_mut()
            .set_ring(Ring::new(id, at, title, body));
        Ok(Value::new_undefined(ctx.clone()))
    }

    fn cancel_ring<'js>(
        &self,
        ctx: &Ctx<'js>,
        arguments: &[Value<'js>],
    ) -> rquickjs::Result<Value<'js>> {
        self.writes(ctx, "phone.rings.cancel")?;

        let id: String = argument(ctx, arguments.first(), CANCEL_RING)?;

        self.kept.borrow_mut().cancel_ring(&id);
        Ok(Value::new_undefined(ctx.clone()))
    }

    fn list_rings<'js>(&self, ctx: &Ctx<'js>, _: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        let rings: Vec<serde_json::Value> =
            self.kept.borrow().rings().iter().map(Ring::shown).collect();

        to_script(ctx, &rings)
    }

    /// `phone.net.fetch`, in an action alone: what came of the request, as
    /// [`answered`] gives it.
    fn fetch<'js>(&self, ctx: &Ctx<'js>, arguments: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        let asking = self.asking(ctx, OFFLINE)?;
        let requested: Requested = argument(ctx, arguments.first(), FETCH)?;
        let fetch = Fetch::of(requested, asking.asks())
            .map_err(|refusal| Exception::throw_type(ctx, refusal))?;

        answered(ctx, asking, Ask::Fetch(fetch))
    }

    /// `phone.ai.ask`, in an action alone: what came of the question, as
    /// [`answered`] gives it.
    fn ask<'js>(&self, ctx: &Ctx<'js>, arguments: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        let asking = self.asking(ctx, UNASKED)?;
        let posed: Posed = argument(ctx, arguments.first(), ASK)?;
        let question = Question::of(posed, asking.asks())
            .map_err(|refusal| Exception::throw_type(ctx, &refusal))?;

        answered(ctx, asking, Ask::Question(question))
    }

    /// What the run asks the call's caller with, in an action alone: any
    /// other call is refused in the words `elsewhere`, and a run that ended
    /// at an ask stops here.
    fn asking(&self, ctx: &Ctx<'_>, elsewhere: &str) -> rquickjs::Result<&Asking> {
        match &self.asking {
            None => Err(Exception::throw_type(ctx, elsewhere)),
            Some(asking) if asking.ended() => Err(stopped(ctx)),
            Some(asking) => Ok(asking),
        }
    }
}

impl p02_box::Host for Host {
    const NAME: &'static str = "phone";
    const MODULE: &'static str = "app.js";

    fn global<'js>(self: &Rc<Self>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
        let phone = Object::new(ctx.clone())?;

        phone.set("storage", p02_box::storage(self, ctx)?)?;
        phone.set(
            "rings",
            object(
                self,
                ctx,
                &[
                    ("set", Self::set_ring),
                    ("cancel", Self::cancel_ring),
                    ("list", Self::list_rings),
                ],
            )?,
        )?;
        phone.set("time", p02_box::time(self, ctx)?)?;
        phone.set("net", object(self, ctx, &[("fetch", Self::fetch)])?)?;
        phone.set("ai", object(self, ctx, &[("ask", Self::ask)])?)?;
        Ok(phone)
    }

    fn storage(&self) -> RefMut<'_, Map<String, serde_json::Value>> {
        RefMut::map(self.kept.borrow_mut(), |kept| &mut kept.storage)
    }

    fn now(&self) -> &Now {
        &self.now
    }

    fn only_reads(&self) -> Option<&'static str> {
        (self.access == Access::ReadOnly).then_some("a screen only reads")
    }

    /// Whether the run ended at an ask: from then on, it stops at once.
    fn ended(&self) -> bool {
        self.asking.as_ref().is_some_and(Asking::ended)
    }
}

/// What the script's call that asked `ask` gets: the answer of the
/// exchange at its place, or the sentence of its failure thrown as a plain
/// `Error`. An ask no exchange answers yet, a fifth, a third question, or
/// one other than asked there before ends the run where it is, and so does
/// any ask after.
fn answered<'js>(ctx: &Ctx<'js>, asking: &Asking, ask: Ask) -> rquickjs::Result<Value<'js>> {
    match asking.answer(ask) {
        Some(Exchange::Fetch {
            fetched: Ok(fetched),
            ..
        }) => to_script(ctx, fetched),
        Some(Exchange::Question {
            answer: Ok(answer), ..
        }) => to_script(ctx, answer),
        Some(
            Exchange::Fetch {
                fetched: Err(failure),
                ..
            }
            | Exchange::Question {
                answer: Err(failure),
                ..
            },
        ) => Err(Exception::throw_message(ctx, failure)),
        None => Err(stopped(ctx)),
    }
}

/// Stops a run its host ended, here, with what no script catches: the
/// engine stops a run whose host ended at its next check, as it stops one
/// out of time, so a loop that nothing else ends is stopped at once.
fn stopped(ctx: &Ctx<'_>) -> rquickjs::Error {
    ctx.eval::<(), _>("for (;;) {}")
        .expect_err("a loop that nothing ends is ended by the stop")
}

/// Whether `text` is one line of `limit` characters at most.
fn one_line(text: &str, limit: usize) -> bool {
    !text.contains(['\n', '\r']) && text.chars().count() <= limit
}
