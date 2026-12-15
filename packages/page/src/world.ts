/**
 * Everything her world's window shows, as one value, and every change to
 * it as a pure function of the previous value and one input: a read of her
 * world, the stream's coming and going, what health says of the language
 * she speaks, the person going from view to view, narrowing the journal,
 * opening a thing's card, the sheet for leaving something and typing
 * there, or the sheet for removing a place, what the daemon answered when
 * they left a thing or removed one, or a place, and what the window it is
 * drawn in says of itself. And what each view holds, worked out from her
 * world as read, the language she speaks and the viewer's clock. Her
 * world's session applies the changes and React reads the value; a
 * reducer that changes nothing returns the value it was given. Nothing
 * here touches the DOM or reads a clock, so the window's rules are tested
 * in Node.
 */
import type {
  GatewayEvent,
  GatewayHealth,
  GatewayReady,
  LeaveThingBody,
  LeaveThingOutcome,
  RemovePlaceOutcome,
  RemoveThingOutcome,
  WorldCharacter,
  WorldDeed,
  WorldEnough,
  WorldEntry,
  WorldHand,
  WorldOutcome,
  WorldPlace,
  WorldThing,
  WorldWords,
} from '@project02/wire/contract';
import type {Frame} from './her-windows.ts';
import {noPortraits, type Portraits} from './portraits.ts';
import type {Connection} from './store.ts';
import {
  formIn,
  whenOf,
  writer,
  type Clock,
  type Drawn,
  type Form,
} from './thread-layout.ts';

/** Her world as a read gave it. */
export type HerWorld = Extract<WorldOutcome, {status: 'ok'}>;

/** Where the person is in the window: one of its three tabs, or a place they opened. */
export type Shows =
  | {readonly kind: 'now' | 'places' | 'journal'}
  | {readonly kind: 'place'; readonly placeId: string};

/** What the person writes in the sheet for leaving something. */
export type Draft = {
  readonly name: string;
  /** One of her world's kinds, by its id. */
  readonly kind: string;
  /** The place it is left in, by its id. */
  readonly place: string;
  readonly note: string;
  /** How many times it is enough for, while the kind chosen runs out. */
  readonly enough?: number;
  /** The one who lives there it is for, by her id; none, it is for anyone. */
  readonly for?: string | undefined;
};

/** Whose lines the journal keeps, narrowed to one of them: the person's, or a character's by her id. */
export type Whose =
  {readonly kind: 'person'} | {readonly kind: 'character'; readonly id: string};

/** A choice in the window, a capsule: its name, what choosing it chooses, and whether it is the one chosen. */
export type Choice<T> = {
  readonly name: string;
  readonly value: T;
  readonly on: boolean;
};

/**
 * A sheet over the window: a thing's card, whose removal was asked for
 * once while it is `confirming`; the sheet for leaving something; or the
 * sheet that asks whether to remove the place the window shows. While
 * what it asks of the daemon is on its way it is `sending`; what the daemon
 * refused, or why it failed, is its `problem` until the person changes
 * something there.
 */
export type Sheet = (
  | {
      readonly kind: 'thing';
      readonly thingId: string;
      readonly confirming: boolean;
    }
  | {readonly kind: 'leave'; readonly draft: Draft}
  | {readonly kind: 'place'; readonly placeId: string}
) & {readonly sending: boolean; readonly problem?: string | undefined};

/** The window's value: each character's portrait, whose rules are portraits.ts's, and everything else it shows. */
export type WorldState = Portraits & {
  /** Whose world the window shows: the address names her. */
  readonly characterId: string;
  readonly connection: Connection;
  /** Her world as last read. */
  readonly world?: HerWorld;
  /** Why her world could not be read, in the daemon's sentence; gone once it is. */
  readonly unread?: string | undefined;
  /** The language she speaks, as health names it, which her world's words are in; none while it names none. */
  readonly language?: string | undefined;
  /** The window her world is drawn in, when it has no frame of its own and the page draws one. */
  readonly frame?: Frame;
  readonly shows: Shows;
  readonly sheet?: Sheet | undefined;
  /** Whose lines the journal keeps, while the person narrowed it to one of them. */
  readonly whose?: Whose | undefined;
};

/** Whose deed a line is, or whom a thing is from, and the name the window gives them: the person, You; the world itself, by its name; a character, by hers; or a plugin of the world's, by its own. */
export type Who =
  | {readonly kind: 'person' | 'world' | 'plugin'; readonly name: string}
  | {readonly kind: 'character'; readonly id: string; readonly name: string};

/** A line of the journal as the window says it: who, what happened, after the name of a plugin whose deed it was, the name it was written with as the window draws it, none for a line of her sleep, when, and that her world was kept in step with what she wrote by it, only when it was. */
export type Line = {
  readonly who: Who;
  readonly what: string;
  readonly name?: Drawn;
  readonly when: string;
  readonly kept?: boolean;
};

/** A character living there: her name, what she is in the middle of, and since when, as her row says them. */
export type Living = {
  readonly id: string;
  readonly name: string;
  readonly busy?: Busy;
  readonly since: string;
};

/** What she is in the middle of: what she said she started, its first letter a capital, or her sleep. */
export type Busy =
  {readonly kind: 'doing'; readonly what: Form} | {readonly kind: 'asleep'};

/** What Now shows: each place somebody is in, with who is there, the first things around them and how many more; the things the person left that nobody living there has seen; and the newest lines of the journal. */
export type Now = {
  readonly here: readonly {
    readonly place: WorldPlace;
    readonly living: readonly Living[];
    readonly around: readonly WorldThing[];
    readonly more: number;
  }[];
  readonly waiting: readonly WorldThing[];
  readonly lately: readonly Line[];
};

/** A place as Places shows it: who is there, its first things, how many more, and whether something there is new. */
export type PlaceCard = {
  readonly place: WorldPlace;
  readonly living: readonly Living[];
  readonly peek: readonly WorldThing[];
  readonly more: number;
  readonly fresh: boolean;
};

/** A day of the journal: its word, and its lines, newest first, each with its time. */
export type Day = {readonly day: string; readonly lines: readonly Line[]};

/** A thing's card: the thing, where it is, its name and its note as the window draws them, and its facts, a label and a value each. */
export type ThingCard = {
  readonly thing: WorldThing;
  readonly place: WorldPlace;
  readonly name: Drawn;
  readonly note?: Drawn;
  readonly facts: readonly {readonly label: string; readonly value: Drawn}[];
};

/** How many lines of the journal Now shows. */
const lately = 4;

/** How many things of a place Places names. */
const peeked = 2;

/** How many things around her Now names: a place's page lists them all. */
const aroundHer = 6;

/** The most times something the person leaves can be enough for. */
export const mostTimes = 12;

const deeds: Readonly<Record<WorldDeed, string>> = {
  went: 'Went to',
  made: 'Made',
  used: 'Used',
  left: 'Left',
  removed: 'Removed',
  started: 'Started',
  went_to_sleep: 'Went to sleep',
  fell_asleep: 'Fell asleep',
  woke_up: 'Woke up',
  finished: 'Finished',
};

export function initialWorldState(characterId: string): WorldState {
  return {
    characterId,
    connection: {status: 'connecting'},
    shows: {kind: 'now'},
    ...noPortraits,
  };
}

/** Every `ready`: the stream is live, and health says the language she speaks. */
export function worldReady(
  state: WorldState,
  snapshot: GatewayReady,
): WorldState {
  const live: WorldState =
    state.connection.status === 'live'
      ? state
      : {...state, connection: {status: 'live'}};

  return languageSaid(live, snapshot.health);
}

/** What health says of the language she speaks, while it lists her. */
export function languageSaid(
  state: WorldState,
  health: GatewayHealth,
): WorldState {
  const language = health.characters.find(
    character => character.id === state.characterId,
  )?.language;

  return language === state.language ? state : {...state, language};
}

/** The address will never work again: the window says why, in place of her world. */
export function worldRefused(state: WorldState, message: string): WorldState {
  return {...state, connection: {status: 'refused', message}};
}

/**
 * A read of her world: it shows what the read gave; a thing's card goes
 * once the thing is no longer there, and a place's sheet once the place is
 * not, whose page then goes back to Places. A read that did not give her
 * world says why, in its place, until one does.
 */
export function worldRead(
  state: WorldState,
  outcome: WorldOutcome,
): WorldState {
  if (outcome.status !== 'ok') {
    return {...state, unread: outcome.message};
  }

  const {sheet, shows} = state;
  const gone =
    sheet?.kind === 'thing'
      ? thingOf(outcome, sheet.thingId) === undefined
      : sheet?.kind === 'place' && !holds(outcome, sheet.placeId);

  return {
    ...state,
    world: outcome,
    unread: undefined,
    shows:
      shows.kind === 'place' && !holds(outcome, shows.placeId)
        ? {kind: 'places'}
        : shows,
    sheet: gone ? undefined : sheet,
  };
}

/**
 * Whether what the stream says calls for her world to be read again: it
 * changed; a turn of a character who lives there began or ended, since
 * that is when she is told what is around her, which is what makes a thing
 * seen, and nothing says so; or health changed, as it does when her
 * language or the person's does, which the words her world is read in
 * follow. Before the window knows her world, any world's change might be
 * hers.
 */
export function readsAgain(state: WorldState, event: GatewayEvent): boolean {
  switch (event.kind) {
    case 'world_changed':
      return state.world === undefined || state.world.id === event.world;
    case 'health_changed':
      return true;
    case 'turn_running':
    case 'turn_completed':
      return (
        event.characterId === state.characterId ||
        state.world?.characters.some(her => her.id === event.characterId) ===
          true
      );
    default:
      return false;
  }
}

/** The person goes to a tab, or a place: a sheet open closes. */
export function looked(state: WorldState, shows: Shows): WorldState {
  return state.sheet === undefined && sameShows(state.shows, shows)
    ? state
    : {...state, shows, sheet: undefined};
}

/** The person opens a thing's card. */
export function thingOpened(state: WorldState, thingId: string): WorldState {
  return {
    ...state,
    sheet: {kind: 'thing', thingId, confirming: false, sending: false},
  };
}

/**
 * The person opens the sheet for leaving something: nothing typed, the
 * world's first kind chosen, in the place they are looking at, else where
 * she is.
 */
export function leaveOpened(state: WorldState): WorldState {
  const {world, shows} = state;

  if (world === undefined) {
    return state;
  }

  const place =
    shows.kind === 'place'
      ? shows.placeId
      : (world.characters.find(her => her.id === state.characterId)?.place ??
        world.places[0]?.id ??
        '');

  return {
    ...state,
    sheet: {
      kind: 'leave',
      draft: portioned(world, {
        name: '',
        kind: world.kinds[0]?.id ?? '',
        place,
        note: '',
      }),
      sending: false,
    },
  };
}

/** The person closes the sheet. One whose ask is on its way stays until the daemon answers it, so the answer is that sheet's own and the person sees it. */
export function sheetClosed(state: WorldState): WorldState {
  return state.sheet === undefined || state.sheet.sending
    ? state
    : {...state, sheet: undefined};
}

/** The person types or chooses in the sheet for leaving something: what the daemon last said of it goes. */
export function drafted(state: WorldState, change: Partial<Draft>): WorldState {
  const {sheet, world} = state;

  return sheet?.kind === 'leave' && world !== undefined
    ? {
        ...state,
        sheet: {
          ...sheet,
          draft: portioned(world, {...sheet.draft, ...change}),
          problem: undefined,
        },
      }
    : state;
}

/** What the sheet would leave: none while it names nothing, or while what it sent is on its way. */
export function toLeave(sheet: Sheet | undefined): LeaveThingBody | undefined {
  if (
    sheet?.kind !== 'leave' ||
    sheet.sending ||
    sheet.draft.name.trim() === ''
  ) {
    return undefined;
  }

  const {name, kind, place, note, enough, for: whom} = sheet.draft;

  return {
    name,
    kind,
    place,
    ...(note.trim() === '' ? {} : {note}),
    ...(enough === undefined ? {} : {enough}),
    ...(whom === undefined ? {} : {for: whom}),
  };
}

/** Whom the sheet for leaving something offers it for, while more than one lives there: Anyone, then each of them, by her id; none while one does. */
export function forChoices(
  world: HerWorld,
  draft: Draft,
): readonly Choice<string | undefined>[] {
  return shared(world)
    ? [
        {name: 'Anyone', value: undefined, on: draft.for === undefined},
        ...world.characters.map(her => ({
          name: her.displayName,
          value: her.id,
          on: draft.for === her.id,
        })),
      ]
    : [];
}

/** Whom a thing was left for, as its row says it: `For Juno`; none for a thing left for anyone. */
export function forWords(
  world: HerWorld,
  thing: WorldThing,
): string | undefined {
  return thing.for === undefined
    ? undefined
    : `For ${nameOf(world, thing.for)}`;
}

/** The person narrows the journal to one hand's lines, or, with none, widens it to everyone's. */
export function narrowed(
  state: WorldState,
  whose: Whose | undefined,
): WorldState {
  return handKey(state.whose) === handKey(whose) ? state : {...state, whose};
}

/** Whose lines the journal can keep, while more than one lives there: All, each of them, and You; none while one does. */
export function journalChoices(
  world: HerWorld,
  whose: Whose | undefined,
): readonly Choice<Whose | undefined>[] {
  if (!shared(world)) {
    return [];
  }

  const kept = handKey(keptBy(world, whose));
  const choices: readonly {name: string; value: Whose | undefined}[] = [
    {name: 'All', value: undefined},
    ...world.characters.map(her => ({
      name: her.displayName,
      value: {kind: 'character', id: her.id} as const,
    })),
    {name: 'You', value: {kind: 'person'}},
  ];

  return choices.map(choice => ({
    ...choice,
    on: handKey(choice.value) === kept,
  }));
}

/** How many times something is enough for, as the sheet for leaving it says it: `Once`, `2 Times` … */
export function timesWords(times: number): string {
  return times === 1 ? 'Once' : `${String(times)} Times`;
}

/** The person presses Remove once: the card asks again, in place. */
export function removeAsked(state: WorldState): WorldState {
  const {sheet} = state;

  return sheet?.kind === 'thing' && !sheet.confirming
    ? {...state, sheet: {...sheet, confirming: true, problem: undefined}}
    : state;
}

/** The person keeps the thing after all: the card is as it was. */
export function removeKept(state: WorldState): WorldState {
  const {sheet} = state;

  return sheet?.kind === 'thing' && sheet.confirming && !sheet.sending
    ? {...state, sheet: {...sheet, confirming: false}}
    : state;
}

/** The thing the card would remove, the second time it is pressed: none before, or while its removal is on its way. */
export function toRemove(sheet: Sheet | undefined): string | undefined {
  return sheet?.kind === 'thing' && sheet.confirming && !sheet.sending
    ? sheet.thingId
    : undefined;
}

/** What the sheet open asks of the daemon is on its way. */
export function sent(state: WorldState): WorldState {
  const {sheet} = state;

  return sheet === undefined || sheet.sending
    ? state
    : {...state, sheet: {...sheet, sending: true, problem: undefined}};
}

/** What the daemon answered when the sheet left something: left, the sheet closes; else it says why, keeping what was typed. */
export function leaveAnswered(
  state: WorldState,
  outcome: LeaveThingOutcome,
): WorldState {
  return state.sheet?.kind === 'leave' && state.sheet.sending
    ? answered(state, state.sheet, outcome)
    : state;
}

/** What the daemon answered when the card removed its thing: removed, the card closes; else it says why, its button as it was. */
export function removeAnswered(
  state: WorldState,
  thingId: string,
  outcome: RemoveThingOutcome,
): WorldState {
  const {sheet} = state;

  return sheet?.kind === 'thing' && sheet.thingId === thingId && sheet.sending
    ? answered(state, {...sheet, confirming: false}, outcome)
    : state;
}

/** The person asks to remove the place the window shows: the sheet that asks whether to remove it opens over its page. */
export function placeRemoveOpened(state: WorldState): WorldState {
  const {shows} = state;

  return shows.kind === 'place'
    ? {
        ...state,
        sheet: {kind: 'place', placeId: shows.placeId, sending: false},
      }
    : state;
}

/** The place the sheet would remove: none while it is not open, or while its removal is on its way. */
export function toRemovePlace(sheet: Sheet | undefined): string | undefined {
  return sheet?.kind === 'place' && !sheet.sending ? sheet.placeId : undefined;
}

/** What the daemon answered when the sheet removed its place: removed, the sheet closes; else it says why. */
export function placeRemoveAnswered(
  state: WorldState,
  placeId: string,
  outcome: RemovePlaceOutcome,
): WorldState {
  const {sheet} = state;

  return sheet?.kind === 'place' && sheet.placeId === placeId && sheet.sending
    ? answered(state, sheet, outcome)
    : state;
}

/** What goes with a place the person removes, as its sheet says it: `The thing in it goes with it.`, `The 3 things in it go with it.`; none for an empty place. */
export function goesWith(place: WorldPlace): string | undefined {
  const count = place.things.length;

  if (count === 0) {
    return undefined;
  }

  return count === 1
    ? 'The thing in it goes with it.'
    : `The ${String(count)} things in it go with it.`;
}

/** A thing the person left that nobody living there has been told of yet. */
export function isUnseen(world: HerWorld, thing: WorldThing): boolean {
  return (
    thing.from.kind === 'person' &&
    !world.characters.some(her => thing.seen.includes(her.id))
  );
}

/**
 * A name or a note of her world as the window draws it: the person's form,
 * what they wrote or her words put into theirs, when it has one, over her
 * own words, as the chat draws the person's line over what she read; else
 * her words alone. Her words are marked with `language`, the language she
 * speaks, when she has one of her own.
 */
export function drawnWords(words: WorldWords, language?: string): Drawn {
  const theirs = words.written ?? words.translation;
  const hers = formIn(words.text, language);

  return theirs === undefined ? hers : {text: theirs, translation: hers};
}

/** What Now shows, at the viewer's `clock`, her words marked with `language`. */
export function nowOf(world: HerWorld, clock: Clock, language?: string): Now {
  const said = momentsOf(clock);

  return {
    here: world.places.flatMap(place => {
      const living = livingIn(world, place.id, clock, language);

      return living.length === 0
        ? []
        : [
            {
              place,
              living,
              around: place.things.slice(0, aroundHer),
              more: Math.max(place.things.length - aroundHer, 0),
            },
          ];
    }),
    waiting: world.places.flatMap(place =>
      place.things.filter(thing => isUnseen(world, thing)),
    ),
    lately: world.journal
      .slice(0, lately)
      .map(entry => lineOf(world, entry, said(entry.when), language)),
  };
}

/** Each place as Places shows it, in the world's order. */
export function placesOf(world: HerWorld, clock: Clock): readonly PlaceCard[] {
  return world.places.map(place => ({
    place,
    living: livingIn(world, place.id, clock),
    peek: place.things.slice(0, peeked),
    more: Math.max(place.things.length - peeked, 0),
    fresh: place.things.some(thing => isUnseen(world, thing)),
  }));
}

/** Who is in the place of id `placeId`, what she is in the middle of and since when, her words marked with `language`. */
export function hereNow(
  world: HerWorld,
  placeId: string,
  clock: Clock,
  language?: string,
): readonly Living[] {
  return livingIn(world, placeId, clock, language);
}

/**
 * Her row, at the viewer's `clock`, her words marked with `language`: her
 * name; what she said she started, in the person's words where they have
 * them, or her sleep; and since that began, or since she came to the place
 * while she is in the middle of neither.
 */
export function livingOf(
  her: WorldCharacter,
  clock: Clock,
  language?: string,
): Living {
  const began = her.doing?.since ?? her.asleepSince ?? her.since;

  return {
    id: her.id,
    name: her.displayName,
    ...busyOf(her, language),
    since: `since ${momentsOf(clock)(began)}`,
  };
}

/** The journal by day, newest first, each line with its time, her words marked with `language`: only the lines of `whose` while the window offers it. */
export function journalOf(
  world: HerWorld,
  clock: Clock,
  language?: string,
  whose?: Whose,
): readonly Day[] {
  const write = writer(clock);
  const days: {day: number; words: string; lines: Line[]}[] = [];
  const kept = keptBy(world, whose);
  const entries =
    kept === undefined
      ? world.journal
      : world.journal.filter(entry => handKey(entry.who) === handKey(kept));

  for (const entry of entries) {
    const written = write(Date.parse(entry.when));
    const line = lineOf(world, entry, written.time, language);
    const last = days.at(-1);

    if (last?.day === written.day) {
      last.lines.push(line);
    } else {
      days.push({day: written.day, words: written.words, lines: [line]});
    }
  }

  return days.map(({words, lines}) => ({day: words, lines}));
}

/**
 * The card of the thing of id `thingId`, as `characterId`'s window shows
 * it, her words marked with `language`: its name and its note; where it
 * is; who left or made it, and when, or the world it came with; and, for a
 * thing the person left, whom it is for when it is for one of them, and
 * whether she has seen it. None once it is gone.
 */
export function thingCard(
  world: HerWorld,
  characterId: string,
  thingId: string,
  clock: Clock,
  language?: string,
): ThingCard | undefined {
  const found = thingOf(world, thingId);

  if (found === undefined) {
    return undefined;
  }

  const {thing, place} = found;
  const came = momentsOf(clock)(thing.came);
  const from = whoOf(world, thing.from);
  const facts: {label: string; value: Drawn}[] = [
    {label: 'Where', value: drawnWords(place.name, language)},
  ];

  switch (from.kind) {
    case 'person':
      facts.push(
        {label: 'Left by', value: {text: `${from.name}, ${came}`}},
        ...(thing.for === undefined
          ? []
          : [{label: 'For', value: {text: nameOf(world, thing.for)}}]),
        {
          label: `Seen by ${nameOf(world, characterId)}`,
          value: {text: thing.seen.includes(characterId) ? 'Yes' : 'Not yet'},
        },
      );
      break;
    case 'plugin':
      facts.push({label: 'Left by', value: {text: `${from.name}, ${came}`}});
      break;
    case 'character':
      facts.push({label: 'Made by', value: {text: `${from.name}, ${came}`}});
      break;
    case 'world':
      facts.push({label: 'Came with', value: drawnWords(world.name, language)});
      break;
  }

  if (thing.enough !== undefined) {
    facts.push({label: 'Enough For', value: {text: timesLeft(thing.enough)}});
  }

  return {
    thing,
    place,
    name: drawnWords(thing.name, language),
    ...(thing.note === undefined
      ? {}
      : {note: drawnWords(thing.note, language)}),
    facts,
  };
}

/** The thing of id `thingId`, and the place it is in. */
function thingOf(
  world: HerWorld,
  thingId: string,
): {readonly thing: WorldThing; readonly place: WorldPlace} | undefined {
  for (const place of world.places) {
    const thing = place.things.find(held => held.id === thingId);

    if (thing !== undefined) {
      return {thing, place};
    }
  }

  return undefined;
}

/** Whether her world holds the place of id `placeId`. */
function holds(world: HerWorld, placeId: string): boolean {
  return world.places.some(place => place.id === placeId);
}

/** Each character living in the place of id `placeId`, as her row says her. */
function livingIn(
  world: HerWorld,
  placeId: string,
  clock: Clock,
  language?: string,
): readonly Living[] {
  return world.characters
    .filter(her => her.place === placeId)
    .map(her => livingOf(her, clock, language));
}

/** What she is in the middle of, her words marked with `language`: none while she is doing nothing she named and is awake. */
function busyOf(
  {doing, asleepSince}: WorldCharacter,
  language: string | undefined,
): {readonly busy?: Busy} {
  if (doing !== undefined) {
    const {text, lang} = drawnWords(doing.what, language);

    return {
      busy: {
        kind: 'doing',
        what: formIn(text.charAt(0).toUpperCase() + text.slice(1), lang),
      },
    };
  }

  return asleepSince === undefined ? {} : {busy: {kind: 'asleep'}};
}

/** `draft`, enough for once unless it says how many times while its kind runs out, and for no number of times while it does not. */
function portioned(world: HerWorld, draft: Draft): Draft {
  const {enough, ...rest} = draft;

  return world.kinds.find(kind => kind.id === draft.kind)?.runsOut === true
    ? {...rest, enough: enough ?? 1}
    : rest;
}

/** How many times a thing is still enough for, as its card says it: `6 times` while none was taken, `5 more times` after. */
function timesLeft({left, of}: WorldEnough): string {
  return `${String(left)} ${left < of ? 'more ' : ''}${left === 1 ? 'time' : 'times'}`;
}

/** A line of the journal, its moment said as `when`, her words marked with `language`: a plugin's deed after its name, as `Fishing left`. */
function lineOf(
  world: HerWorld,
  entry: WorldEntry,
  when: string,
  language: string | undefined,
): Line {
  const who = whoOf(world, entry.who);
  const deed = deeds[entry.what];
  const named = namedBy(entry);

  return {
    who,
    what: who.kind === 'plugin' ? `${who.name} ${deed.toLowerCase()}` : deed,
    ...(named === undefined ? {} : {name: drawnWords(named, language)}),
    when,
    ...(entry.kept === true ? {kept: true} : {}),
  };
}

/** The words a line of the journal names: the place she went to, what she started, nothing of her sleep, else the thing, or the place when it names none. */
function namedBy(entry: WorldEntry): WorldWords | undefined {
  switch (entry.what) {
    case 'went':
      return entry.place.name;
    case 'started':
      return entry.doing;
    case 'went_to_sleep':
    case 'fell_asleep':
    case 'woke_up':
      return undefined;
    case 'made':
    case 'used':
    case 'finished':
    case 'left':
    case 'removed':
      return entry.thing?.name ?? entry.place.name;
  }
}

function whoOf(world: HerWorld, hand: WorldHand): Who {
  switch (hand.kind) {
    case 'person':
      return {kind: 'person', name: 'You'};
    case 'world':
      return {kind: 'world', name: drawnWords(world.name).text};
    case 'character':
      return {kind: 'character', id: hand.id, name: nameOf(world, hand.id)};
    case 'plugin':
      return {kind: 'plugin', name: hand.name};
  }
}

/** A character living there by her name; one who no longer does, by her id. */
function nameOf(world: HerWorld, characterId: string): string {
  return (
    world.characters.find(her => her.id === characterId)?.displayName ??
    characterId
  );
}

/** Whether more than one lives there: the window then offers to choose among them. */
function shared(world: HerWorld): boolean {
  return world.characters.length > 1;
}

/** The narrowing the journal keeps: `whose` while the window offers it, else none, everyone's. */
function keptBy(world: HerWorld, whose: Whose | undefined): Whose | undefined {
  return shared(world) &&
    (whose?.kind !== 'character' ||
      world.characters.some(her => her.id === whose.id))
    ? whose
    : undefined;
}

/** A hand as one word, to tell two apart; none is everyone's. */
function handKey(hand: WorldHand | undefined): string {
  return hand === undefined
    ? 'all'
    : hand.kind === 'character'
      ? `character ${hand.id}`
      : hand.kind;
}

/** How a moment of her world is said where no day stands above it, at the viewer's `clock`: as the chat says when a message was read. */
export function momentsOf(clock: Clock): (at: string) => string {
  const write = writer(clock);

  return at => whenOf(write, clock.now, Date.parse(at));
}

/** What the daemon answered of what `sheet` sent: done, it closes; else it says why. */
function answered(
  state: WorldState,
  sheet: Sheet,
  outcome: LeaveThingOutcome | RemoveThingOutcome | RemovePlaceOutcome,
): WorldState {
  return outcome.status === 'ok'
    ? {...state, sheet: undefined}
    : {...state, sheet: {...sheet, sending: false, problem: outcome.message}};
}

function sameShows(one: Shows, other: Shows): boolean {
  const keyOf = (shows: Shows): string =>
    shows.kind === 'place' ? `place ${shows.placeId}` : shows.kind;

  return keyOf(one) === keyOf(other);
}
