import {describe, expect, it} from 'vitest';

import type {
  GatewayHealth,
  GatewayReady,
  WorldCharacter,
  WorldEntry,
  WorldHand,
  WorldPlace,
  WorldThing,
} from '@project02/wire/contract';
import type {Clock} from './thread-layout.ts';
import {
  drafted,
  drawnWords,
  forChoices,
  forWords,
  goesWith,
  hereNow,
  initialWorldState,
  journalChoices,
  journalOf,
  languageSaid,
  leaveAnswered,
  leaveOpened,
  looked,
  narrowed,
  nowOf,
  placeRemoveAnswered,
  placeRemoveOpened,
  placesOf,
  readsAgain,
  removeAnswered,
  removeAsked,
  removeKept,
  sent,
  sheetClosed,
  thingCard,
  thingOpened,
  timesWords,
  toLeave,
  toRemove,
  toRemovePlace,
  worldRead,
  worldReady,
  worldRefused,
  type HerWorld,
  type WorldState,
} from './world.ts';

/** The moment the tests call now: Thursday, November 26, 2026, at 10:40 AM in London. */
const now = Date.parse('2026-11-26T10:40:00.000Z');
const london: Clock = {now, locale: 'en-US', timeZone: 'Europe/London'};

/** A moment that day, or a day before it, as `26T10:10`, the way the daemon writes one. */
function at(dayAndTime: string): string {
  return `2026-11-${dayAndTime}:00.000Z`;
}

function thing(
  id: string,
  from: WorldHand,
  more: Partial<WorldThing> = {},
): WorldThing {
  return {
    id,
    name: {text: id},
    icon: 'grid',
    tint: 'gray',
    from,
    came: at('20T09:00'),
    seen: [],
    ...more,
  };
}

const world = {kind: 'world'} as const;
const person = {kind: 'person'} as const;
const mira = {kind: 'character', id: 'mira'} as const;
const fishing = {kind: 'plugin', id: 'fishing', name: 'Fishing'} as const;

/** Who a line of the journal is by, as the window names them. */
const you = {kind: 'person', name: 'You'} as const;
const her = {kind: 'character', id: 'mira', name: 'Mira'} as const;

function place(id: string, name: string, things: WorldThing[]): WorldPlace {
  return {
    id,
    name: {text: name},
    icon: 'bed',
    tint: 'indigo',
    things,
    comesWithWorld: true,
  };
}

function entry(
  when: string,
  who: WorldHand,
  what: WorldEntry['what'],
  placeName: string,
  thingName?: string,
): WorldEntry {
  return {
    when: at(when),
    who,
    what,
    place: {id: placeName.toLowerCase(), name: {text: placeName}},
    ...(thingName === undefined
      ? {}
      : {thing: {id: thingName, name: {text: thingName}}}),
  };
}

/** Mira, in the studio since 10:10 today. */
const miraThere: WorldCharacter = {
  id: 'mira',
  displayName: 'Mira',
  place: 'studio',
  since: at('26T10:10'),
};

/**
 * The Port: Mira in the studio since 10:10 today; in the flat a table of
 * the world's, honey the person left that she has not seen, and tea she
 * has; a pencil she made; and a journal of twelve lines over three days.
 */
const port: HerWorld = {
  status: 'ok',
  id: 'the-port',
  name: {text: 'The Port'},
  places: [
    place('flat', 'The Flat', [
      thing('table', world),
      thing('honey', person, {
        name: {text: 'A jar of honey'},
        icon: 'fork',
        tint: 'orange',
        came: at('26T10:32'),
        note: {text: 'For your toast.'},
      }),
      thing('tea', person, {came: at('25T18:05'), seen: ['mira']}),
      thing('pencil', mira, {came: at('24T20:00')}),
    ]),
    place('studio', 'The Studio', [thing('proofs', world)]),
    place('bakery', 'The Bakery', []),
  ],
  characters: [miraThere],
  journal: [
    entry('26T10:32', person, 'left', 'The Flat', 'A jar of honey'),
    entry('26T10:10', mira, 'went', 'The Studio'),
    entry('26T09:30', mira, 'used', 'The Flat', 'Teapot'),
    entry('25T22:40', mira, 'made', 'The Flat', 'Paper boat'),
    {
      ...entry('25T21:15', mira, 'started', 'The Flat'),
      doing: {text: 'Folding paper'},
    },
    entry('25T18:05', person, 'removed', 'The Flat', 'Bread'),
    entry('25T08:00', fishing, 'left', 'The Flat', 'Trout'),
    entry('25T07:45', mira, 'finished', 'The Flat', 'Toast'),
    entry('25T07:00', mira, 'woke_up', 'The Flat'),
    entry('25T00:20', mira, 'went_to_sleep', 'The Flat'),
    entry('22T23:10', mira, 'fell_asleep', 'The Bakery'),
    entry('22T08:00', {kind: 'character', id: 'juno'}, 'went', 'The Bakery'),
  ],
  kinds: [
    {id: 'gift', name: 'Gift', icon: 'gift', tint: 'pink', runsOut: false},
    {id: 'food', name: 'Food', icon: 'fork', tint: 'orange', runsOut: true},
  ],
  plugins: [],
  lore: [],
};

/** The Port with Juno living there too, in the bakery since 9:00 today. */
const shared: HerWorld = {
  ...port,
  characters: [
    miraThere,
    {id: 'juno', displayName: 'Juno', place: 'bakery', since: at('26T09:00')},
  ],
};

/** Health that lists Mira, speaking `language` when one is given. */
function health(language?: string): GatewayHealth {
  return {
    protocolVersion: 22,
    homeRoot: '/home/person/.project02',
    userDisplayName: 'Sam',
    config: {diagnostics: []},
    packages: {diagnostics: []},
    characters: [
      {
        id: 'mira',
        displayName: 'Mira',
        ...(language === undefined ? {} : {language}),
        enabled: true,
        builtIn: true,
        state: 'ready',
      },
    ],
    connectors: [],
    accounts: [],
    chatgpt: {state: 'signed_out'},
  };
}

/** The stream's first frame, health as `said`. */
function ready(said: GatewayHealth = health()): GatewayReady {
  return {
    protocolVersion: 22,
    health: said,
    confirmations: [],
    pairings: [],
    turns: [],
    chats: [],
  };
}

/** Mira's world's window, live, her world read. */
function read(): WorldState {
  return worldRead(worldReady(initialWorldState('mira'), ready()), port);
}

describe("her world's window", () => {
  it('shows on Now each place somebody is in with who is there since when and the first six things there with how many more, the things the person left that nobody living there has seen, and the newest four lines of the journal, at their time today and by their day before', () => {
    const shown = nowOf(port, london);
    const crowded: HerWorld = {
      ...port,
      places: port.places.map(where =>
        where.id === 'studio'
          ? {
              ...where,
              things: Array.from({length: 8}, (_, at) =>
                thing(`thing-${String(at)}`, world),
              ),
            }
          : where,
      ),
    };

    expect(
      nowOf(crowded, london).here.map(({around, more}) => [
        around.map(near => near.id),
        more,
      ]),
    ).toEqual([
      [['thing-0', 'thing-1', 'thing-2', 'thing-3', 'thing-4', 'thing-5'], 2],
    ]);

    expect(
      shown.here.map(({place: where, living}) => [where.id, living]),
    ).toEqual([
      ['studio', [{id: 'mira', name: 'Mira', since: 'since 10:10 AM'}]],
    ]);
    expect(shown.waiting.map(left => left.id)).toEqual(['honey']);
    expect(shown.lately).toEqual([
      {
        who: you,
        what: 'Left',
        name: {text: 'A jar of honey'},
        when: '10:32 AM',
      },
      {
        who: her,
        what: 'Went to',
        name: {text: 'The Studio'},
        when: '10:10 AM',
      },
      {
        who: her,
        what: 'Used',
        name: {text: 'Teapot'},
        when: '9:30 AM',
      },
      {
        who: her,
        what: 'Made',
        name: {text: 'Paper boat'},
        when: 'Yesterday',
      },
    ]);
    expect(
      hereNow(port, 'studio', {...london, now: Date.parse(at('27T09:00'))}),
    ).toEqual([{id: 'mira', name: 'Mira', since: 'since Yesterday'}]);
    expect(nowOf({...port, journal: []}, london).lately).toEqual([]);
  });

  it("says on her row what she is doing, in the person's words where they have them and her own marked with her language where they do not, its first letter a capital, or that she sleeps, and since that began", () => {
    const herRow = (her: Partial<WorldCharacter>) =>
      hereNow(
        {...port, characters: [{...miraThere, ...her}]},
        'studio',
        london,
        'ja',
      );

    expect(
      herRow({
        doing: {
          what: {text: '釣り', translation: 'fishing'},
          since: at('26T09:35'),
        },
      }),
    ).toEqual([
      {
        id: 'mira',
        name: 'Mira',
        busy: {kind: 'doing', what: {text: 'Fishing'}},
        since: 'since 9:35 AM',
      },
    ]);
    expect(
      herRow({doing: {what: {text: '釣り'}, since: at('26T09:35')}})[0]?.busy,
    ).toEqual({kind: 'doing', what: {text: '釣り', lang: 'ja'}});
    expect(herRow({asleepSince: at('25T23:10')})).toEqual([
      {
        id: 'mira',
        name: 'Mira',
        busy: {kind: 'asleep'},
        since: 'since Yesterday',
      },
    ]);
  });

  it("says the journal by day, newest first, each day in the words the chat gives a day and each line with its time, who did what, a plugin's deed after its name, and the name it was written with or what she started, none on a line of her sleep, a character the world no longer has by her id", () => {
    expect(journalOf(port, london)).toEqual([
      {
        day: 'Today',
        lines: [
          {
            who: you,
            what: 'Left',
            name: {text: 'A jar of honey'},
            when: '10:32 AM',
          },
          {
            who: her,
            what: 'Went to',
            name: {text: 'The Studio'},
            when: '10:10 AM',
          },
          {
            who: her,
            what: 'Used',
            name: {text: 'Teapot'},
            when: '9:30 AM',
          },
        ],
      },
      {
        day: 'Yesterday',
        lines: [
          {
            who: her,
            what: 'Made',
            name: {text: 'Paper boat'},
            when: '10:40 PM',
          },
          {
            who: her,
            what: 'Started',
            name: {text: 'Folding paper'},
            when: '9:15 PM',
          },
          {who: you, what: 'Removed', name: {text: 'Bread'}, when: '6:05 PM'},
          {
            who: {kind: 'plugin', name: 'Fishing'},
            what: 'Fishing left',
            name: {text: 'Trout'},
            when: '8:00 AM',
          },
          {who: her, what: 'Finished', name: {text: 'Toast'}, when: '7:45 AM'},
          {who: her, what: 'Woke up', when: '7:00 AM'},
          {who: her, what: 'Went to sleep', when: '12:20 AM'},
        ],
      },
      {
        day: 'Sunday',
        lines: [
          {who: her, what: 'Fell asleep', when: '11:10 PM'},
          {
            who: {kind: 'character', id: 'juno', name: 'juno'},
            what: 'Went to',
            name: {text: 'The Bakery'},
            when: '8:00 AM',
          },
        ],
      },
    ]);
  });

  it('narrows the journal, while more than one lives there, to the lines of one of them or of the person, the choice pressed shown as chosen, and keeps every line while one lives there or once the one chosen no longer does', () => {
    const said = (days: ReturnType<typeof journalOf>) =>
      days.flatMap(({lines}) =>
        lines.map(line => `${line.who.name} ${line.what}`),
      );
    const toJuno = narrowed(read(), {kind: 'character', id: 'juno'});
    const everyLine = said(journalOf(shared, london));

    expect(journalChoices(port, undefined)).toEqual([]);
    expect(journalChoices(shared, toJuno.whose)).toEqual([
      {name: 'All', value: undefined, on: false},
      {name: 'Mira', value: {kind: 'character', id: 'mira'}, on: false},
      {name: 'Juno', value: {kind: 'character', id: 'juno'}, on: true},
      {name: 'You', value: {kind: 'person'}, on: false},
    ]);
    expect(said(journalOf(shared, london, undefined, toJuno.whose))).toEqual([
      'Juno Went to',
    ]);
    expect(
      said(journalOf(shared, london, undefined, {kind: 'person'})),
    ).toEqual(['You Left', 'You Removed']);
    expect(
      journalChoices(shared, {kind: 'character', id: 'nova'}).at(0)?.on,
    ).toBe(true);
    expect(
      said(
        journalOf(shared, london, undefined, {kind: 'character', id: 'nova'}),
      ),
    ).toEqual(everyLine);
    expect(said(journalOf(port, london, undefined, {kind: 'person'}))).toEqual(
      said(journalOf(port, london)),
    );
    expect(narrowed(toJuno, {kind: 'character', id: 'juno'})).toBe(toJuno);
    expect(narrowed(toJuno, undefined).whose).toBeUndefined();
  });

  it('shows on Places each place in the order of her world, who is there, its first two things and how many more, and New while something the person left there is not seen', () => {
    expect(
      placesOf(port, london).map(card => ({
        place: card.place.id,
        living: card.living.map(her => her.id),
        peek: card.peek.map(held => held.id),
        more: card.more,
        fresh: card.fresh,
      })),
    ).toEqual([
      {
        place: 'flat',
        living: [],
        peek: ['table', 'honey'],
        more: 2,
        fresh: true,
      },
      {
        place: 'studio',
        living: ['mira'],
        peek: ['proofs'],
        more: 0,
        fresh: false,
      },
      {place: 'bakery', living: [], peek: [], more: 0, fresh: false},
    ]);
  });

  it("gives a thing's card where it is and who left or made it and when, or the world it came with, for a thing the person left whether she has seen it and, on its card and its row, whom it is for, and for a thing that runs out how many times it is still enough for; and none once it is gone", () => {
    const factsOf = (id: string, within = port) =>
      thingCard(within, 'mira', id, london)?.facts.map(
        ({label, value}) => `${label}: ${value.text}`,
      );
    const enoughFor = (left: number, of: number) =>
      factsOf('cake', {
        ...port,
        places: [
          place('flat', 'The Flat', [
            thing('cake', person, {enough: {left, of}}),
          ]),
        ],
      })?.at(-1);

    expect(factsOf('honey')).toEqual([
      'Where: The Flat',
      'Left by: You, 10:32 AM',
      'Seen by Mira: Not yet',
    ]);
    expect([
      enoughFor(1, 1),
      enoughFor(6, 6),
      enoughFor(5, 6),
      enoughFor(1, 6),
    ]).toEqual([
      'Enough For: 1 time',
      'Enough For: 6 times',
      'Enough For: 5 more times',
      'Enough For: 1 more time',
    ]);
    expect(factsOf('tea')).toEqual([
      'Where: The Flat',
      'Left by: You, Yesterday',
      'Seen by Mira: Yes',
    ]);
    expect(factsOf('pencil')).toEqual([
      'Where: The Flat',
      'Made by: Mira, Tuesday',
    ]);
    expect(factsOf('proofs')).toEqual([
      'Where: The Studio',
      'Came with: The Port',
    ]);
    expect(
      factsOf('trout', {
        ...port,
        places: [
          place('lake', 'The Lake', [
            thing('trout', fishing, {
              came: at('26T10:05'),
              enough: {left: 1, of: 1},
            }),
          ]),
        ],
      }),
    ).toEqual([
      'Where: The Lake',
      'Left by: Fishing, 10:05 AM',
      'Enough For: 1 time',
    ]);
    expect(thingCard(port, 'mira', 'gone', london)).toBeUndefined();

    const forJuno = thing('cake', person, {came: at('26T10:00'), for: 'juno'});

    expect(
      factsOf('cake', {
        ...shared,
        places: [place('flat', 'The Flat', [forJuno])],
      }),
    ).toEqual([
      'Where: The Flat',
      'Left by: You, 10:00 AM',
      'For: Juno',
      'Seen by Mira: Not yet',
    ]);
    expect(forWords(shared, forJuno)).toBe('For Juno');
    expect(forWords(shared, thing('tea', person))).toBeUndefined();
  });

  it('shows her world as each read gives it, says why in its place when a read does not until one does, lets go of the card of a thing no longer there, and reads again when her world changes or a turn of hers begins or ends', () => {
    const opened = thingOpened(read(), 'honey');
    const failed = worldRead(opened, {
      status: 'failed',
      message: 'Her world could not be reached.',
    });
    const honeyless: HerWorld = {
      ...port,
      places: port.places.map(held => ({
        ...held,
        things: held.things.filter(kept => kept.id !== 'honey'),
      })),
    };

    const live = read();

    expect(live.connection).toEqual({status: 'live'});
    expect(worldReady(live, ready())).toBe(live);
    expect(failed.unread).toBe('Her world could not be reached.');
    expect(worldRead(failed, port)).toMatchObject({unread: undefined});
    expect(worldRead(opened, port).sheet).toMatchObject({thingId: 'honey'});
    expect(worldRead(opened, honeyless).sheet).toBeUndefined();
    expect(worldRefused(read(), 'Gone.').connection).toEqual({
      status: 'refused',
      message: 'Gone.',
    });

    const turn = (characterId: string) =>
      ({
        kind: 'turn_completed',
        characterId,
        conversationId: 'conv-1',
        status: 'completed',
      }) as const;

    expect([
      readsAgain(read(), {kind: 'world_changed', world: 'the-port'}),
      readsAgain(read(), {kind: 'world_changed', world: 'the-yard'}),
      readsAgain(initialWorldState('mira'), {
        kind: 'world_changed',
        world: 'the-yard',
      }),
      readsAgain(read(), turn('mira')),
      readsAgain(read(), turn('nova')),
      readsAgain(read(), {
        kind: 'turn_running',
        characterId: 'mira',
        conversationId: 'conv-1',
        writing: true,
      }),
      readsAgain(read(), {kind: 'health_changed', health: health('ja')}),
      readsAgain(read(), {kind: 'phone_changed', characterId: 'mira'}),
    ]).toEqual([true, false, true, true, false, true, true, false]);
  });

  it("takes the language she speaks from health, from the stream's first frame and as health changes, and draws each name and note as the person reads it, the person's form over her own words where it has one, her words alone where it has none, and her words marked with her language", () => {
    const speaking = worldReady(initialWorldState('mira'), ready(health('ja')));
    const room = {text: '部屋', translation: 'The Room'};
    const honey = {text: 'ハチミツの瓶', written: 'A jar of honey'};
    const note = {text: 'トーストにどうぞ。', written: 'For your toast.'};
    const translated: HerWorld = {
      ...port,
      places: [
        {
          ...place('heya', '部屋', [
            thing('honey', person, {name: honey, note}),
          ]),
          name: room,
        },
      ],
      journal: [
        {
          ...entry('26T10:32', person, 'left', '部屋', 'honey'),
          thing: {id: 'honey', name: honey},
        },
      ],
    };

    expect(speaking.language).toBe('ja');
    expect(languageSaid(speaking, health('ja'))).toBe(speaking);
    expect(languageSaid(speaking, health()).language).toBeUndefined();
    expect(drawnWords(room, 'ja')).toEqual({
      text: 'The Room',
      translation: {text: '部屋', lang: 'ja'},
    });
    expect(drawnWords(honey, 'ja')).toEqual({
      text: 'A jar of honey',
      translation: {text: 'ハチミツの瓶', lang: 'ja'},
    });
    expect(drawnWords({text: '部屋'}, 'ja')).toEqual({
      text: '部屋',
      lang: 'ja',
    });
    expect(drawnWords({text: 'The Flat'})).toEqual({text: 'The Flat'});
    expect(nowOf(translated, london, 'ja').lately[0]?.name).toEqual(
      drawnWords(honey, 'ja'),
    );

    const card = thingCard(translated, 'mira', 'honey', london, 'ja');

    expect(card?.name).toEqual(drawnWords(honey, 'ja'));
    expect(card?.note).toEqual({
      text: 'For your toast.',
      translation: {text: 'トーストにどうぞ。', lang: 'ja'},
    });
    expect(card?.facts[0]).toEqual({
      label: 'Where',
      value: drawnWords(room, 'ja'),
    });
  });

  it('opens the sheet for leaving something with nothing typed and the first kind, in the place looked at or else where she is; leaves only what has a name, and a note only when one is written; leaves what runs out enough for once until the person says how many times, and for none once a kind that does not run out is chosen; while more than one lives there, leaves it for anyone or for one of them; stays open while what it sent is on its way; says what the daemon refused and keeps what was typed until it changes; and closes once it is left', () => {
    const fromNow = leaveOpened(read());
    const fromFlat = leaveOpened(
      looked(read(), {kind: 'place', placeId: 'flat'}),
    );
    const foodFirst = leaveOpened(
      worldRead(read(), {...port, kinds: [...port.kinds].reverse()}),
    );

    expect(fromNow.sheet).toEqual({
      kind: 'leave',
      draft: {name: '', kind: 'gift', place: 'studio', note: ''},
      sending: false,
    });
    expect(fromFlat.sheet).toMatchObject({draft: {place: 'flat'}});
    expect(foodFirst.sheet).toMatchObject({draft: {kind: 'food', enough: 1}});
    expect(toLeave(fromNow.sheet)).toBeUndefined();
    expect(toLeave(drafted(fromNow, {name: '  '}).sheet)).toBeUndefined();

    const named = drafted(fromNow, {name: 'Honey', kind: 'food', note: ' '});
    const eight = drafted(named, {enough: 8});

    expect(toLeave(named.sheet)).toEqual({
      name: 'Honey',
      kind: 'food',
      place: 'studio',
      enough: 1,
    });
    expect(toLeave(drafted(named, {note: 'For toast.'}).sheet)).toMatchObject({
      note: 'For toast.',
    });
    expect(toLeave(eight.sheet)).toMatchObject({enough: 8});
    expect(toLeave(drafted(eight, {kind: 'gift'}).sheet)).toEqual({
      name: 'Honey',
      kind: 'gift',
      place: 'studio',
    });
    expect(
      toLeave(drafted(drafted(eight, {kind: 'gift'}), {kind: 'food'}).sheet),
    ).toMatchObject({enough: 1});
    expect([1, 2, 12].map(timesWords)).toEqual(['Once', '2 Times', '12 Times']);

    const forJuno = drafted(named, {for: 'juno'});
    const draft = {name: 'Honey', kind: 'gift', place: 'studio', note: ''};

    expect(forChoices(port, draft)).toEqual([]);
    expect(forChoices(shared, {...draft, for: 'juno'})).toEqual([
      {name: 'Anyone', value: undefined, on: false},
      {name: 'Mira', value: 'mira', on: false},
      {name: 'Juno', value: 'juno', on: true},
    ]);
    expect(toLeave(forJuno.sheet)).toMatchObject({for: 'juno'});
    expect(toLeave(drafted(forJuno, {for: undefined}).sheet)).toEqual(
      toLeave(named.sheet),
    );

    const sending = sent(named);
    const refused = leaveAnswered(sending, {
      status: 'refused',
      reason: 'invalid_note',
      message: 'A note is not blank, and is 280 characters at most.',
    });

    expect(toLeave(sending.sheet)).toBeUndefined();
    expect(sent(sending)).toBe(sending);
    expect(sheetClosed(sending)).toBe(sending);
    expect(leaveAnswered(named, {status: 'failed', message: 'No.'})).toBe(
      named,
    );
    expect(refused.sheet).toMatchObject({
      draft: {name: 'Honey', kind: 'food'},
      sending: false,
      problem: 'A note is not blank, and is 280 characters at most.',
    });
    expect(drafted(refused, {note: ''}).sheet?.problem).toBeUndefined();
    expect(
      leaveAnswered(sending, {status: 'ok', thing: thing('honey', person)})
        .sheet,
    ).toBeUndefined();
    expect(sheetClosed(named).sheet).toBeUndefined();

    const nothingOpen = read();

    expect(sheetClosed(nothingOpen)).toBe(nothingOpen);
    expect(leaveOpened(initialWorldState('mira')).sheet).toBeUndefined();
  });

  it('takes two presses to remove a thing from its card: the first asks again in place and Cancel keeps it; the second sends; removed, the card closes, and refused, it says why with its button as it was; going to another view closes it, and going where the window is already changes nothing', () => {
    const card = thingOpened(read(), 'honey');
    const asked = removeAsked(card);

    expect(toRemove(card.sheet)).toBeUndefined();
    expect(asked.sheet).toMatchObject({confirming: true});
    expect(removeAsked(asked)).toBe(asked);
    expect(removeKept(asked).sheet).toMatchObject({confirming: false});
    expect(removeKept(card)).toBe(card);
    expect(toRemove(asked.sheet)).toBe('honey');

    const removing = sent(asked);

    expect(toRemove(removing.sheet)).toBeUndefined();
    expect(removeAnswered(removing, 'tea', {status: 'ok'})).toBe(removing);
    expect(removeAnswered(removing, 'honey', {status: 'ok'}).sheet).toBe(
      undefined,
    );
    expect(
      removeAnswered(removing, 'honey', {
        status: 'refused',
        reason: 'unknown_thing',
        message: 'There is no thing "honey" in The Port.',
      }).sheet,
    ).toEqual({
      kind: 'thing',
      thingId: 'honey',
      confirming: false,
      sending: false,
      problem: 'There is no thing "honey" in The Port.',
    });
    expect(looked(card, {kind: 'journal'})).toMatchObject({
      shows: {kind: 'journal'},
      sheet: undefined,
    });
    const onNow = read();

    expect(looked(onNow, {kind: 'now'})).toBe(onNow);
    expect(
      looked(looked(read(), {kind: 'place', placeId: 'flat'}), {
        kind: 'place',
        placeId: 'studio',
      }).shows,
    ).toEqual({kind: 'place', placeId: 'studio'});
  });

  it("asks on a sheet over a place's page, and only there, whether to remove the place, saying what goes with it; the sheet sends once, says why the daemon refused and stays, and closes once the place is removed; a read without the place lets go of its sheet and goes back to Places", () => {
    const onNow = read();
    const asking = placeRemoveOpened(
      looked(onNow, {kind: 'place', placeId: 'studio'}),
    );
    const removing = sent(asking);
    const studioless: HerWorld = {
      ...port,
      places: port.places.filter(held => held.id !== 'studio'),
    };

    expect(placeRemoveOpened(onNow)).toBe(onNow);
    expect(asking.sheet).toEqual({
      kind: 'place',
      placeId: 'studio',
      sending: false,
    });
    expect(toRemovePlace(asking.sheet)).toBe('studio');
    expect(toRemovePlace(removing.sheet)).toBeUndefined();
    expect(placeRemoveAnswered(removing, 'flat', {status: 'ok'})).toBe(
      removing,
    );
    expect(
      placeRemoveAnswered(removing, 'studio', {
        status: 'refused',
        reason: 'someone_there',
        message: 'The Studio cannot be removed while Mira is there.',
      }).sheet,
    ).toEqual({
      kind: 'place',
      placeId: 'studio',
      sending: false,
      problem: 'The Studio cannot be removed while Mira is there.',
    });
    expect(
      placeRemoveAnswered(removing, 'studio', {status: 'ok'}).sheet,
    ).toBeUndefined();
    expect(worldRead(asking, port)).toMatchObject({
      shows: {kind: 'place', placeId: 'studio'},
      sheet: {placeId: 'studio'},
    });
    expect(worldRead(asking, studioless)).toMatchObject({
      shows: {kind: 'places'},
      sheet: undefined,
    });
    expect(port.places.map(goesWith)).toEqual([
      'The 4 things in it go with it.',
      'The thing in it goes with it.',
      undefined,
    ]);
  });
});
