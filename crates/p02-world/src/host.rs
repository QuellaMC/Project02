//! The `world` a plugin's call reaches, the one thing it has beside the
//! language: what the plugin keeps, its storage and its rings; the time the
//! call is made at, in her world's calendar where the person is; and, when
//! its manifest says it puts things in her world, its own things there. It
//! all is a copy, which the call's caller keeps or drops, and a call that
//! only reads changes none of it.

use std::cell::{RefCell, RefMut};
use std::cmp;
use std::rc::Rc;

use p02_box::{Host as _, Now, argument, is_blank, object, to_script};
use p02_core::Timestamp;
use p02_shared::Identifier;
use rquickjs::{Ctx, Exception, Object, Value};
use serde::Deserialize;
use serde_json::Map;

use crate::kept::{Kept, MOST_RINGS, Ring};
use crate::living::{Putting, Things};

const SET_RING: &str = "world.rings.set takes {id, at, her}: an id that is not blank, at in whole \
                        milliseconds since the epoch and, if it has one, her, the id of a \
                        character living there";
const CANCEL_RING: &str = "world.rings.cancel takes the id of a ring, which is text";
const PUT: &str = "world.things.put takes {place, name, kind, enough, icon, tint}: the id of a \
                   place and a name, which are text, and, if it has them, the name of a kind, \
                   how many times it is enough for, and the names of an icon and a tint, each not \
                   blank";
const TAKE: &str = "world.things.take takes {place, name}: the id of a place and a name, which \
                    are text";

/// What one call's `world` works on: the time of the call, why the call
/// only reads when it does, a copy of what its plugin keeps, who lives
/// there, by id, and, when its plugin's manifest says it puts things in her
/// world, the world's things.
pub(crate) struct Host {
    now: Now,
    only_reads: Option<&'static str>,
    kept: RefCell<Kept>,
    living: Vec<Identifier>,
    things: Option<RefCell<Things>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RingArgument {
    id: String,
    at: i64,
    her: Option<Identifier>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Taking {
    place: String,
    name: String,
}

impl Host {
    pub(crate) fn new(
        now: Now,
        only_reads: Option<&'static str>,
        kept: Kept,
        living: Vec<Identifier>,
        things: Option<Things>,
    ) -> Rc<Self> {
        Rc::new(Self {
            now,
            only_reads,
            kept: RefCell::new(kept),
            living,
            things: things.map(RefCell::new),
        })
    }

    /// What the call leaves its plugin keeping.
    pub(crate) fn kept(&self) -> Kept {
        self.kept.borrow().clone()
    }

    /// The world's things as the call leaves them, with what it put and
    /// took: none when it reached none.
    pub(crate) fn things(&self) -> Option<Things> {
        self.things.as_ref().map(|things| things.borrow().clone())
    }

    /// A ring set at an instant before the call's is set for the call's.
    fn set_ring<'js>(
        &self,
        ctx: &Ctx<'js>,
        arguments: &[Value<'js>],
    ) -> rquickjs::Result<Value<'js>> {
        self.writes(ctx, "world.rings.set")?;

        let RingArgument { id, at, her } = argument(ctx, arguments.first(), SET_RING)?;
        let at = Timestamp::from_unix_millis(at)
            .filter(|_| !is_blank(&id) && her.as_ref().is_none_or(|her| self.living.contains(her)))
            .ok_or_else(|| Exception::throw_type(ctx, SET_RING))?;
        let ring = Ring::new(id, cmp::max(at, self.now.at().clone()), her);

        if !self.kept.borrow_mut().set_ring(ring) {
            return Err(Exception::throw_type(
                ctx,
                &format!("world.rings.set sets no more rings: a plugin holds {MOST_RINGS} at most"),
            ));
        }

        Ok(Value::new_undefined(ctx.clone()))
    }

    fn cancel_ring<'js>(
        &self,
        ctx: &Ctx<'js>,
        arguments: &[Value<'js>],
    ) -> rquickjs::Result<Value<'js>> {
        self.writes(ctx, "world.rings.cancel")?;

        let id: String = argument(ctx, arguments.first(), CANCEL_RING)?;

        self.kept.borrow_mut().cancel_ring(&id);
        Ok(Value::new_undefined(ctx.clone()))
    }

    fn list_rings<'js>(&self, ctx: &Ctx<'js>, _: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        let rings: Vec<serde_json::Value> =
            self.kept.borrow().rings().iter().map(Ring::shown).collect();

        to_script(ctx, &rings)
    }

    fn put<'js>(&self, ctx: &Ctx<'js>, arguments: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        const PUTS: &str = "world.things.put";

        self.writes(ctx, PUTS)?;

        let things = self.reached(ctx, PUTS)?;
        let putting: Putting = argument(ctx, arguments.first(), PUT)?;

        if [&putting.icon, &putting.tint]
            .into_iter()
            .flatten()
            .any(|look| is_blank(look))
        {
            return Err(Exception::throw_type(ctx, PUT));
        }

        let put = things.borrow_mut().put(putting);

        put.map_err(|why| Exception::throw_type(ctx, &format!("{PUTS} puts nothing: {why}")))?;
        Ok(Value::new_undefined(ctx.clone()))
    }

    fn take<'js>(&self, ctx: &Ctx<'js>, arguments: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        const TAKES: &str = "world.things.take";

        self.writes(ctx, TAKES)?;

        let things = self.reached(ctx, TAKES)?;
        let Taking { place, name } = argument(ctx, arguments.first(), TAKE)?;
        let took = things.borrow_mut().take(&place, &name);
        let took = took
            .map_err(|why| Exception::throw_type(ctx, &format!("{TAKES} takes nothing: {why}")))?;

        to_script(ctx, &took)
    }

    fn list_things<'js>(&self, ctx: &Ctx<'js>, _: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
        let listed = self.reached(ctx, "world.things.list")?.borrow().list();

        to_script(ctx, &listed)
    }

    /// The world's things, which `function` reaches only when its plugin's
    /// manifest says it puts things in her world, and refuses otherwise.
    /// What a script hands a function may run more of it, so each borrows
    /// them only once it has read what it was handed.
    fn reached(&self, ctx: &Ctx<'_>, function: &str) -> rquickjs::Result<&RefCell<Things>> {
        self.things.as_ref().ok_or_else(|| {
            Exception::throw_type(
                ctx,
                &format!(
                    "{function} reaches no things here: a plugin must say it puts things in her \
                     world, with things: true in its manifest"
                ),
            )
        })
    }
}

impl p02_box::Host for Host {
    const NAME: &'static str = "world";
    const MODULE: &'static str = "plugin.js";

    fn global<'js>(self: &Rc<Self>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
        let world = Object::new(ctx.clone())?;

        world.set("storage", p02_box::storage(self, ctx)?)?;
        world.set(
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
        world.set("time", p02_box::time(self, ctx)?)?;
        world.set(
            "things",
            object(
                self,
                ctx,
                &[
                    ("put", Self::put),
                    ("take", Self::take),
                    ("list", Self::list_things),
                ],
            )?,
        )?;
        Ok(world)
    }

    fn storage(&self) -> RefMut<'_, Map<String, serde_json::Value>> {
        RefMut::map(self.kept.borrow_mut(), |kept| &mut kept.storage)
    }

    fn now(&self) -> &Now {
        &self.now
    }

    fn only_reads(&self) -> Option<&'static str> {
        self.only_reads
    }
}
