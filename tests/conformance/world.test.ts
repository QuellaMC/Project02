import {existsSync, readFileSync} from 'node:fs';
import {join} from 'node:path';

import {expect, it} from 'vitest';

import {startDaemon, type Daemon} from './harness/daemon.ts';
import {frameOf, openEvents, own} from './harness/events.ts';
import {
  characterJson,
  configJson,
  createHome,
  level,
  needsStood,
  passageMd,
  pluginJs,
  worldJson,
} from './harness/home.ts';
import {
  calling,
  completion,
  herself,
  messagesOf,
  reply,
  startModelServer,
  systemLines,
  toolResults,
  whatCameBack,
  whatSheRead,
  type Answer,
  type ModelRequest,
  type ModelServer,
} from './harness/model-server.ts';
import {
  converse,
  hostField,
  saveConfig,
  wireOf,
  type Wire,
} from './harness/wire.ts';

/** How her note ends while she is awake, naming what she goes, makes, uses, starts something and sleeps with. */
const how =
  'To go, world.go; to make something where you are, world.make; to use something that is here, world.use; to say what you start doing, world.do; to go to sleep, world.sleep.';

/** How her note ends while she sleeps. */
const howAsleep =
  'To go, world.go; to make something where you are, world.make; to use something that is here, world.use; to say what you start doing, world.do. Any of them wakes you.';

/** Where else her note says she can go from the flat of Mira's world. */
const fromTheFlat =
  'From here you can go to The Studio ("studio") or The Bakery ("bakery"), or somewhere else.';

/** What is in the flat of Mira's world before anyone changes it, as her note says it. */
const inTheFlat = 'Kitchen table; Tin of pencils; Teapot (drink); Bed; Bike';

/** A world as a client reads it, as far as these tests look into it. */
type Seen = {
  readonly name: Words;
  readonly places: readonly {
    readonly id: string;
    readonly name: Words;
    readonly things: readonly {
      readonly id: string;
      readonly name: Words;
      readonly seen: readonly string[];
    }[];
  }[];
  readonly journal: readonly unknown[];
};

/** A name or a note of a world as a client reads it: as the world has it, and the person's form beside it. */
type Words = {
  readonly text: string;
  readonly written?: string;
  readonly translation?: string;
};

/** The world a character lives in, Mira unless another is named, as a client reads it. */
async function worldOf(wire: Wire, characterId = 'mira'): Promise<Seen> {
  return (await wire.world(characterId)) as Seen;
}

/** What a place of a world holds, as a client reads it. */
function thingsIn(
  world: Seen,
  place: string,
): Seen['places'][number]['things'] {
  return world.places.find(held => held.id === place)?.things ?? [];
}

/** A fresh home where Mira answers through `model`. */
function miraHome(model: ModelServer): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
  });
}

/** The world Juno lives in, whose package is in the home: a kitchen with a kettle in it, and a garden. */
const yard = {
  id: 'the-yard',
  name: 'The Yard',
  places: [
    {id: 'kitchen', name: 'The Kitchen', things: [{name: 'Kettle'}]},
    {
      id: 'garden',
      name: 'The Garden',
      icon: 'leaf',
      tint: 'mint',
      things: [
        {name: 'Bench', icon: 'bench', tint: 'brown'},
        {name: 'Apple tree'},
      ],
    },
  ],
};

async function stop(daemon: Daemon): Promise<void> {
  daemon.signal('SIGINT');
  await daemon.exit();
}

/** The yard's package, as a home's `worlds` folder holds it. */
const yardPackage = {
  'the-yard': {'project02.world.json': worldJson(yard)},
};

/** A plugin of the yard's that tells her it is raining, naming her and the place she is in. */
const rain = pluginJs(
  'rain',
  'The Rain',
  'export function tells({her}) {\n' +
    "  return ['It is raining on the yard.', her.id + ' hears it in ' + her.place + '.'];\n" +
    '}',
);

/** What is known about the yard: four passages, in the order of their files' names, the first of two paragraphs. */
const yardLore = {
  'bench.md': passageMd(
    'The Bench',
    ['bench'],
    'Grandfather built the bench from the old barn door.\n\nIt wobbles if two sit at one end.',
  ),
  'gate.md': passageMd(
    'The Gate',
    ['gate', 'latch'],
    'The gate sticks in wet weather.',
  ),
  'hens.md': passageMd(
    'The Hens',
    ['hen', 'hens', 'eggs'],
    'Three hens, each named after an aunt.',
  ),
  'kettle.md': passageMd(
    'The Kettle',
    ['kettle', 'tea'],
    'The kettle whistles half a note flat.',
  ),
};

/** A home where its characters answer through `model`, Juno among them, who lives in the yard, and Zeta, whose package names no world. */
function yardHome(model: ModelServer): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
        }),
      },
      zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
    },
    worlds: yardPackage,
  });
}

/** A home where its characters answer through `model`, Juno and Nell among them, whose packages both name the yard, and Zeta, whose package names no world. */
function togetherHome(model: ModelServer): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
        }),
      },
      nell: {
        'project02.character.json': characterJson('nell', 'Nell', {
          world: 'the-yard',
        }),
      },
      zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
    },
    worlds: yardPackage,
  });
}

/** What her note says of the yard's garden, before how she acts, to one there with nobody. */
const aloneInTheGarden =
  '- You are in The Garden. Here: Bench; Apple tree. From here you can go to The Kitchen ("kitchen"), or somewhere else.';

/** Who lives in the world `characterId` lives in, each with the place she is in, as a client reads it. */
async function whoIsWhere(
  wire: Wire,
  characterId: string,
): Promise<readonly string[]> {
  const world = (await wire.world(characterId)) as {
    readonly characters: readonly {
      readonly id: string;
      readonly place: string;
    }[];
  };

  return world.characters.map(({id, place}) => `${id} in ${place}`);
}

/** The note on where she is that a request showed her, none when it showed none. */
function whereShe(request: ModelRequest | undefined): string | undefined {
  return systemLines(request).find(line => line.startsWith('- You are in '));
}

function toolNames(request: ModelRequest | undefined): readonly string[] {
  return (
    request?.body as {
      readonly tools: readonly {readonly function: {readonly name: string}}[];
    }
  ).tools.map(tool => tool.function.name);
}

/** A document of the world `world` keeps in the home. */
function worldFile(home: string, world: string, path: string): unknown {
  return JSON.parse(
    readFileSync(join(home, 'world-data', world, path), 'utf8'),
  ) as unknown;
}

/** What the journal of the world `world` says happened, in order. */
function journal(home: string, world: string): unknown[] {
  return readFileSync(join(home, 'world-data', world, 'journal.jsonl'), 'utf8')
    .trimEnd()
    .split('\n')
    .map(line => JSON.parse(line) as unknown);
}

it('world.told: in a fresh home, Mira is told from her first turn where she is in the world her package brings, what is there and where else she can go, and the home keeps that world, apart from her data', async () => {
  const model = await startModelServer();
  const home = miraHome(model);
  const say = await converse(wireOf(await startDaemon(home)), 'mira');

  model.answer(reply('hi.'));
  await say('Hello?', 'hello');

  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Flat. Here: ${inTheFlat}. ${fromTheFlat} ${how}`,
  );
  expect(worldFile(home, 'the-port', 'world.json')).toMatchObject({
    name: 'The Port',
    places: [
      {id: 'flat', name: 'The Flat', icon: 'bed', tint: 'indigo'},
      {id: 'studio', name: 'The Studio', icon: 'printer', tint: 'graphite'},
      {id: 'bakery', name: 'The Bakery', icon: 'bread', tint: 'orange'},
    ],
    characters: {mira: {place: 'flat', since: expect.any(String) as string}},
  });
  expect(worldFile(home, 'the-port', 'places/studio.json')).toMatchObject({
    things: [
      {name: 'Printing machines', icon: 'printer', from: 'world'},
      {name: 'Proofs', icon: 'doc', tint: 'gray', from: 'world'},
    ],
  });
  expect(
    existsSync(join(home, 'character-data', 'mira', 'plugin-data', 'world')),
  ).toBe(false);
});

it('world.from-her-file: a character whose file held her world inside it, as files did before a world had a package of its own, lives on in the world the home keeps for her, where she was', async () => {
  const wire = wireOf(
    await startDaemon(
      createHome({
        characters: {
          juno: {
            'project02.character.json': characterJson('juno', 'Juno', {
              world: yard,
            }),
          },
        },
        'world-data': {
          'the-yard': {
            'world.json': JSON.stringify({
              name: 'The Yard',
              places: [
                {
                  id: 'kitchen',
                  name: 'The Kitchen',
                  icon: 'grid',
                  tint: 'gray',
                },
                {id: 'garden', name: 'The Garden', icon: 'leaf', tint: 'mint'},
              ],
              characters: {
                juno: {place: 'garden', since: new Date().toISOString()},
              },
            }),
          },
        },
      }),
    ),
  );

  expect(await wire.world('juno')).toMatchObject({
    status: 'ok',
    name: {text: 'The Yard'},
    characters: [{id: 'juno', place: 'garden'}],
  });
});

it("world.plugins-tell: what a plugin of her world tells her, which may name her and the place she is in, comes to her as something she read, and her world's notes are as they were; a plugin whose telling fails tells her nothing, and her turn goes on", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
        }),
      },
    },
    worlds: {
      'the-yard': {
        ...yardPackage['the-yard'],
        plugins: {
          'rain.js': rain,
          'storm.js': pluginJs(
            'storm',
            'The Storm',
            "export function tells() { throw new Error('no storm today'); }",
          ),
        },
      },
    },
  });
  const say = await converse(wireOf(await startDaemon(home)), 'juno');

  model.answer(reply('hi.'));

  expect(await say('Hello?', 'hello')).toMatchObject({
    status: 'completed',
    messages: [{}, {speakerId: 'juno'}],
  });

  expect(whatSheRead(model.requests[0])).toEqual([
    '## world · rain',
    'It is raining on the yard.',
    'juno hears it in kitchen.',
  ]);
  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Kitchen. Here: Kettle. From here you can go to The Garden ("garden"), or somewhere else. ${how}`,
  );
  expect(
    systemLines(model.requests[0]).filter(
      line => line.includes('raining') || line.includes('storm'),
    ),
  ).toEqual([]);
});

it("world.plugins-move: a plugin of her world begins at the first read of it, her turn's, and sets a ring due then, which rings and puts a trout where she is: she is told of it as of any new thing, and the stream says her world changed before her turn ends; the person's look finds it from the plugin by name, with the journal's line; and when she eats it, her tool call reads what the plugin answers", async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({project02: model.settings}),
      characters: {
        juno: {
          'project02.character.json': characterJson('juno', 'Juno', {
            world: 'the-yard',
          }),
        },
      },
      worlds: {
        'the-yard': {
          ...yardPackage['the-yard'],
          plugins: {
            'fishing.js': pluginJs(
              'fishing',
              'Fishing',
              "export function began() { world.rings.set({id: 'bite', at: 0}); }\n" +
                'export function rang() {\n' +
                "  world.things.put({place: 'kitchen', name: 'Trout', kind: 'food'});\n" +
                '}\n' +
                'export function used({her, thing}) {\n' +
                '  return `${her.id} ate the ${thing.name.toLowerCase()} (${thing.kind}, ${thing.left} left).`;\n' +
                '}',
              {things: true},
            ),
          },
        },
      },
    }),
  );
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const say = await converse(wire, 'juno');
  const fishing = {kind: 'plugin', id: 'fishing', name: 'Fishing'};

  model.answer(
    reply('A fish.'),
    calling(['world_use', {thing: 'trout'}]),
    reply('Lovely.'),
  );
  await say('Anything new?', 'new');

  const ended = await events.next(
    frameOf('turn_completed', {clientMessageId: 'new'}),
  );

  expect(
    events.frames
      .slice(0, events.frames.indexOf(ended))
      .filter(frameOf('world_changed', {world: 'the-yard'})),
  ).toHaveLength(1);
  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Kitchen. Here: Kettle; Trout (food, 1 left), which was not here before. From here you can go to The Garden ("garden"), or somewhere else. ${how}`,
  );
  expect(await wire.world('juno')).toMatchObject({
    places: [
      {
        id: 'kitchen',
        things: [
          {name: {text: 'Kettle'}, from: {kind: 'world'}},
          {name: {text: 'Trout'}, from: fishing, enough: {left: 1, of: 1}},
        ],
      },
      {id: 'garden'},
    ],
    journal: [
      {
        who: fishing,
        what: 'left',
        place: {id: 'kitchen'},
        thing: {name: {text: 'Trout'}},
      },
    ],
  });

  await say('Hungry?', 'hungry');

  expect(toolResults(model.requests[2])).toEqual([
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.use',
      output: {
        used: {name: 'Trout', left: 0},
        then: 'juno ate the trout (food, 0 left).',
      },
    },
  ]);
});

it("world.plugins-wake: with her heartbeat off, a ring for everyone of a plugin of her world that says it wakes her comes due, and she takes the moment her heartbeat gives her, in its words, the model sent what the plugin tells her then; once the person says it may not wake her, its next ring's time passes and she takes none, nor at the ring of a plugin that does not say it wakes her, and both ring at the next read of her world, that of her next moment, which a ring for her alone begins", async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({project02: model.settings}),
      characters: {
        juno: {
          'project02.character.json': characterJson('juno', 'Juno', {
            world: 'the-yard',
          }),
        },
      },
      'character-data': {
        juno: {'config.json': configJson({project02: {heartbeat: 'off'}})},
      },
      worlds: {
        'the-yard': {
          ...yardPackage['the-yard'],
          plugins: {
            'bell.js': pluginJs(
              'bell',
              'The Bell',
              "export function began() { world.rings.set({id: 'toll', at: world.time.now() + 1000}); }\n" +
                'export function rang(ring) {\n' +
                "  world.storage.set('tolls', (world.storage.get('tolls') ?? 0) + 1);\n" +
                "  world.rings.set({id: 'toll', at: ring.at + 5000});\n" +
                '}\n' +
                'export function tells() {\n' +
                "  const tolls = world.storage.get('tolls');\n" +
                "  return tolls ? [`The bell has tolled ${tolls} time${tolls === 1 ? '' : 's'}.`] : null;\n" +
                '}',
              {wakes: true},
            ),
            'chime.js': pluginJs(
              'chime',
              'The Chime',
              "export function began() { world.rings.set({id: 'chime', at: world.time.now() + 7500, her: 'juno'}); }\n" +
                "export function rang() { world.storage.set('rang', true); }\n" +
                "export function tells() { return world.storage.get('rang') ? ['The chime rang for Juno.'] : null; }",
              {wakes: true},
            ),
            'fog.js': pluginJs(
              'fog',
              'The Fog',
              "export function began() { world.rings.set({id: 'fog', at: world.time.now() + 5000}); }\n" +
                "export function rang() { world.storage.set('rolled', true); }\n" +
                "export function tells() { return world.storage.get('rolled') ? ['Fog rolled in.'] : null; }",
            ),
          },
        },
      },
    }),
  );
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const heartbeatsMoment =
    /<time_of_your_own>\nNobody has written to you\. It is [^\n]+\nNobody is waiting for an answer, and this time is yours\. If there is something you want them to read, send a message\. Anything else stays your own thought\.\n<\/time_of_your_own>/u;

  model.answer(reply('The bell.'), reply('The chime.'));
  // Her world's plugins begin at its first read, this look.
  await wire.world('juno');
  await events.next(own('turn_running', 'juno'));
  await events.next(own('turn_completed', 'juno'));

  expect(whatSheRead(model.requests[0])).toEqual([
    '## world · bell',
    'The bell has tolled 1 time.',
  ]);
  expect(String(messagesOf(model.requests[0]).at(-1)?.content)).toMatch(
    heartbeatsMoment,
  );
  expect(await wire.letPluginWake('juno', 'bell', false)).toEqual({
    status: 'ok',
  });
  expect(await wire.letPluginWake('juno', 'fog', true)).toEqual({
    status: 'refused',
    reason: 'cannot_wake',
    message: 'The Fog cannot wake her, so there is nothing to change.',
  });
  expect(await wire.letPluginWake('juno', 'kettle', true)).toEqual({
    status: 'refused',
    reason: 'unknown_plugin',
    message: 'There is no plugin "kettle" in her world.',
  });

  await events.next(own('turn_running', 'juno'));
  await events.next(own('turn_completed', 'juno'));

  expect(whatSheRead(model.requests[1])).toEqual([
    '## world · bell',
    'The bell has tolled 2 times.',
    '## world · chime',
    'The chime rang for Juno.',
    '## world · fog',
    'Fog rolled in.',
  ]);
});

it("world.plugins-added: a plugin's file the person chooses for her world is shown first, and that changes nothing; added, her world lists it after the plugins it comes with, as the person's to remove, and she is told its line on her next turn; a file of the id of a plugin her world comes with, and one that holds no plugin, are refused in a sentence; removed, it tells her nothing more, what it kept is gone, and a thing it left is still there as the world's own", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
        }),
      },
    },
    worlds: {
      'the-yard': {
        ...yardPackage['the-yard'],
        plugins: {
          'rain.js': pluginJs(
            'rain',
            'The Rain',
            "export function tells() { return ['It is raining on the yard.']; }",
          ),
        },
      },
    },
  });
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'juno');
  const market = pluginJs(
    'market',
    'Market Day',
    'export function began() {\n' +
      "  world.storage.set('stalls', 3);\n" +
      "  world.things.put({place: 'kitchen', name: 'Apples', kind: 'food'});\n" +
      '}\n' +
      "export function tells() { return ['The market is on.']; }",
    {things: true},
  );
  const itMay = ['Keep its own data', 'Tell her what is happening there'];
  const rain = {
    id: 'rain',
    name: 'The Rain',
    summary: 'The Rain, in her world.',
    version: '1.0.0',
    icon: 'cloud',
    tint: 'blue',
    itMay,
    wakes: false,
    mayWake: true,
    added: false,
  };
  const plugins = async () =>
    ((await wire.world('juno')) as {readonly plugins: readonly unknown[]})
      .plugins;
  const kept = join(home, 'world-data', 'the-yard', 'plugins', 'market.json');

  expect(await wire.previewPlugin('juno', market)).toEqual({
    status: 'ok',
    id: 'market',
    name: 'Market Day',
    summary: 'Market Day, in her world.',
    version: '1.0.0',
    icon: 'cloud',
    tint: 'blue',
    itMay: [...itMay, 'Put things in her world'],
  });
  expect(await plugins()).toEqual([rain]);

  expect(await wire.addPlugin('juno', market)).toEqual({
    status: 'ok',
    id: 'market',
  });
  expect(await plugins()).toEqual([
    rain,
    {
      ...rain,
      id: 'market',
      name: 'Market Day',
      summary: 'Market Day, in her world.',
      itMay: [...itMay, 'Put things in her world'],
      added: true,
    },
  ]);

  model.answer(reply('Apples!'), reply('Just the rain.'));
  await say('Anything on today?', 'today');

  expect(whatSheRead(model.requests[0])).toEqual([
    '## world · rain',
    'It is raining on the yard.',
    '## world · market',
    'The market is on.',
  ]);
  expect(
    await wire.addPlugin('juno', pluginJs('rain', 'Rain of My Own', '')),
  ).toEqual({
    status: 'refused',
    reason: 'comes_with_world',
    message: 'Her world comes with a plugin of the same id, The Rain.',
  });
  expect(await wire.previewPlugin('juno', pluginJs('fair', ' ', ''))).toEqual({
    status: 'refused',
    reason: 'not_a_plugin',
    message: 'Manifest name must not be blank.',
  });
  expect(existsSync(kept)).toBe(true);

  expect(await wire.removePlugin('juno', 'market')).toEqual({status: 'ok'});
  expect(existsSync(kept)).toBe(false);
  expect(await wire.world('juno')).toMatchObject({
    places: [
      {
        id: 'kitchen',
        things: [
          {name: {text: 'Kettle'}},
          {name: {text: 'Apples'}, from: {kind: 'world'}},
        ],
      },
      {id: 'garden'},
    ],
    plugins: [rain],
  });
  expect(await wire.removePlugin('juno', 'rain')).toEqual({
    status: 'refused',
    reason: 'comes_with_world',
    message: 'The Rain comes with her world and cannot be removed.',
  });

  await say('And now?', 'now');

  expect(whatSheRead(model.requests[1])).toEqual([
    '## world · rain',
    'It is raining on the yard.',
  ]);
});

it("world.go: she goes to a place of her world's by its name in any case, and to somewhere new, which her world then holds; each answer says where she is and what is there, and her next turn's note says she is there", async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const say = await converse(wireOf(await startDaemon(home)), 'juno');
  const went = (place: object, here: readonly object[]) => ({
    status: 'accepted',
    pluginId: 'world',
    toolName: 'world.go',
    output: {place, here},
  });

  model.answer(
    calling(['world_go', {place: 'the garden'}]),
    calling(['world_go', {place: 'The Shed'}]),
    reply('Out in the shed.'),
    reply('Still here.'),
  );
  await say('Where are you?', 'where');
  await say('And now?', 'now');

  expect(toolResults(model.requests[2])).toEqual([
    went({id: 'garden', name: 'The Garden'}, [
      {name: 'Bench'},
      {name: 'Apple tree'},
    ]),
    went({id: 'the-shed', name: 'The Shed'}, []),
  ]);
  expect(whereShe(model.requests[3])).toBe(
    `- You are in The Shed. From here you can go to The Kitchen ("kitchen") or The Garden ("garden"), or somewhere else. ${how}`,
  );
  expect(worldFile(home, 'the-yard', 'world.json')).toMatchObject({
    places: [
      {id: 'kitchen'},
      {id: 'garden', icon: 'leaf', tint: 'mint'},
      {id: 'the-shed', name: 'The Shed', icon: 'grid', tint: 'gray'},
    ],
    characters: {juno: {place: 'the-shed'}},
  });
  expect(journal(home, 'the-yard')).toEqual([
    {
      when: expect.any(String) as string,
      who: {character: 'juno'},
      what: 'went',
      place: {id: 'garden', name: 'The Garden'},
    },
    {
      when: expect.any(String) as string,
      who: {character: 'juno'},
      what: 'went',
      place: {id: 'the-shed', name: 'The Shed'},
    },
  ]);
});

it('world.make-and-use: she makes a thing of a kind where she is, which stays there, and uses it by its name in any case, food she made being gone once she has; what is not there she cannot use, and she reads a sentence saying what is', async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const say = await converse(wireOf(await startDaemon(home)), 'juno');

  model.answer(
    calling(['world_make', {name: 'Pancakes', kind: 'food'}]),
    calling(
      ['world_use', {thing: 'pancakes'}],
      ['world_use', {thing: 'Spoon'}],
    ),
    reply('Breakfast.'),
  );
  await say('Hungry?', 'hungry');

  const [made, used, refused] = toolResults(model.requests[2]);

  expect([made, used, refused]).toEqual([
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.make',
      output: {
        made: {name: 'Pancakes', kind: 'food', enough: 1},
        place: {id: 'kitchen', name: 'The Kitchen'},
      },
    },
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.use',
      output: {used: {name: 'Pancakes', left: 0}},
    },
    {
      status: 'rejected',
      pluginId: 'world',
      toolName: 'world.use',
      reason: 'thing_not_found',
      message: 'There is no "Spoon" here. Here: Kettle.',
    },
  ]);
  expect(worldFile(home, 'the-yard', 'places/kitchen.json')).toEqual({
    things: [
      {
        id: expect.any(String) as string,
        name: 'Kettle',
        icon: 'grid',
        tint: 'gray',
        kind: 'other',
        from: 'world',
        came: expect.any(String) as string,
      },
    ],
  });
  expect(journal(home, 'the-yard')).toMatchObject([
    {what: 'made', place: {id: 'kitchen'}, thing: {name: 'Pancakes'}},
    {what: 'finished', place: {id: 'kitchen'}, thing: {name: 'Pancakes'}},
  ]);
});

it('world.restart: her world is as she left it after the daemon restarts: where she went, and what she made there', async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const first = await startDaemon(home);
  const sayFirst = await converse(wireOf(first), 'juno');

  model.answer(
    calling(['world_go', {place: 'The Shed'}]),
    calling(['world_make', {name: 'Birdhouse'}]),
    reply('Made you something.'),
  );
  await sayFirst('What are you doing?', 'doing');
  await stop(first);

  const say = await converse(wireOf(await startDaemon(home)), 'juno');

  model.answer(reply('Still in the shed.'));
  await say('Where are you now?', 'after');

  expect(whereShe(model.requests.at(-1))).toBe(
    `- You are in The Shed. Here: Birdhouse. From here you can go to The Kitchen ("kitchen") or The Garden ("garden"), or somewhere else. ${how}`,
  );
});

it('world.none: a character whose package brings no world is told nothing of one and offered none of its tools', async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const say = await converse(wireOf(await startDaemon(home)), 'zeta');

  model.answer(reply('Hello.'));
  await say('Hello?', 'hello');

  const offered = toolNames(model.requests[0]);

  expect(whereShe(model.requests[0])).toBeUndefined();
  expect(offered).toContain('send_message');

  for (const tool of [
    'world_go',
    'world_make',
    'world_use',
    'world_do',
    'world_sleep',
  ]) {
    expect(offered).not.toContain(tool);
  }
});

it("world.doing: she says what she starts doing, in her words: the answer gives them back, her next turn's note says what she is doing and since when, and her world's journal has the line", async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const say = await converse(wireOf(await startDaemon(home)), 'juno');

  model.answer(
    calling(['world_do', {what: 'Reading in the sun'}]),
    reply('Reading.'),
    reply('Still reading.'),
  );
  await say('What are you up to?', 'up');
  await say('And now?', 'now');

  expect(toolResults(model.requests[1])).toEqual([
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.do',
      output: {doing: 'Reading in the sun'},
    },
  ]);
  expect(herself(model.requests[2])).toBe(
    '- What you are doing: Reading in the sun. You started just now.',
  );
  expect(journal(home, 'the-yard')).toEqual([
    {
      when: expect.any(String) as string,
      who: {character: 'juno'},
      what: 'started',
      place: {id: 'kitchen', name: 'The Kitchen'},
      doing: 'Reading in the sun',
    },
  ]);
});

it("world.sleep: she goes to sleep where she is: her next turn's note says she is asleep and since when, and that anything she does in her world wakes her; going somewhere then wakes her, its answer says so, and the journal has her going to sleep and waking", async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const say = await converse(wireOf(await startDaemon(home)), 'juno');

  model.answer(
    calling(['world_sleep', {}]),
    reply('Night.'),
    calling(['world_go', {place: 'garden'}]),
    reply('Up and out.'),
  );
  await say('Tired?', 'tired');
  await say('Morning!', 'morning');

  expect(toolResults(model.requests[1])).toEqual([
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.sleep',
      output: {asleep: true},
    },
  ]);
  expect(herself(model.requests[2])).toBe(
    '- You are asleep. You fell asleep just now.',
  );
  expect(whereShe(model.requests[2])).toBe(
    `- You are in The Kitchen. Here: Kettle. From here you can go to The Garden ("garden"), or somewhere else. ${howAsleep}`,
  );
  expect(toolResults(model.requests[3]).at(-1)).toEqual({
    status: 'accepted',
    pluginId: 'world',
    toolName: 'world.go',
    output: {
      place: {id: 'garden', name: 'The Garden'},
      here: [{name: 'Bench'}, {name: 'Apple tree'}],
      woke: true,
    },
  });
  expect(journal(home, 'the-yard')).toMatchObject([
    {who: {character: 'juno'}, what: 'went_to_sleep', place: {id: 'kitchen'}},
    {who: {character: 'juno'}, what: 'woke_up', place: {id: 'kitchen'}},
    {who: {character: 'juno'}, what: 'went', place: {id: 'garden'}},
  ]);
});

/** A home where Juno answers through `model`, living in the yard, her package saying she has needs: hunger and tiredness, and a sweet tooth of her own. */
function sweetHome(model: ModelServer): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
          needs: {
            own: [
              {
                id: 'sweet-tooth',
                name: 'Sweet Tooth',
                grows: 'Craves Sweets',
                hours: 12,
                feels: [
                  'You would like something sweet.',
                  'You want something sweet.',
                  'You are craving something sweet.',
                ],
                easedBy: ['cake'],
              },
            ],
          },
        }),
      },
    },
    worlds: yardPackage,
  });
}

it('world.needs: she is told each of her needs that is at a little or more, in their order, hunger, tiredness and then her own, and none of them while she sleeps', async () => {
  const model = await startModelServer();
  const home = sweetHome(model);
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'juno');

  await worldOf(wire, 'juno');
  needsStood(home, 'the-yard', 'juno', {
    hunger: level(50_000),
    tiredness: level(70_000),
    'sweet-tooth': {...level(90_000), hours: 12},
  });
  model.answer(calling(['world_sleep', {}]), reply('Night.'), reply('Zzz.'));
  await say('How are you?', 'how');
  await say('Asleep?', 'asleep');

  expect(herself(model.requests[0])).toBe(
    '- You are a little hungry. You are tired. You are craving something sweet.',
  );
  expect(herself(model.requests[2])).toBe(
    '- You are asleep. You fell asleep just now.',
  );
});

it('world.eats: she eats food she made, which eases her hunger: her next note says nothing of hunger and one less of it left, and once she eats the last of it, it is gone from its place', async () => {
  const model = await startModelServer();
  const home = miraHome(model);
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'mira');

  await worldOf(wire);
  needsStood(home, 'the-port', 'mira', {hunger: level(70_000)});
  model.answer(
    calling(['world_make', {name: 'Soup', kind: 'food', enough: 2}]),
    calling(['world_use', {thing: 'soup'}]),
    reply('Soup.'),
    calling(['world_use', {thing: 'Soup'}]),
    reply('All gone.'),
  );
  await say('Hungry?', 'hungry');
  await say('More?', 'more');

  expect(herself(model.requests[0])).toBe('- You are hungry.');
  expect(toolResults(model.requests[2])).toEqual([
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.make',
      output: {
        made: {name: 'Soup', kind: 'food', enough: 2},
        place: {id: 'flat', name: 'The Flat'},
      },
    },
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.use',
      output: {used: {name: 'Soup', left: 1}},
    },
  ]);
  expect(systemLines(model.requests[3])).not.toContain('- You are hungry.');
  expect(whereShe(model.requests[3])).toBe(
    `- You are in The Flat. Here: ${inTheFlat}; Soup (food, 1 left). ${fromTheFlat} ${how}`,
  );
  expect(toolResults(model.requests[4]).at(-1)).toEqual({
    status: 'accepted',
    pluginId: 'world',
    toolName: 'world.use',
    output: {used: {name: 'Soup', left: 0}},
  });
  expect(
    thingsIn(await worldOf(wire), 'flat').map(thing => thing.name.text),
  ).toEqual(['Kitchen table', 'Tin of pencils', 'Teapot', 'Bed', 'Bike']);
});

it("world.no-needs: a character whose package says nothing of needs is offered all five of her world's tools and told nothing of needs, and what her world kept of needs she once had is let go", async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'juno');

  await worldOf(wire, 'juno');
  needsStood(home, 'the-yard', 'juno', {
    hunger: level(90_000),
    tiredness: level(90_000),
  });
  model.answer(reply('Hello.'));
  await say('Hello?', 'hello');

  expect(
    toolNames(model.requests[0]).filter(name => name.startsWith('world_')),
  ).toEqual(['world_go', 'world_make', 'world_use', 'world_do', 'world_sleep']);
  expect(systemLines(model.requests[0]).join('\n')).not.toMatch(
    /hungry|tired/u,
  );
  expect(worldFile(home, 'the-yard', 'world.json')).not.toHaveProperty(
    'characters.juno.needs',
  );
});

it('world.needs-read: the person reads her needs as they stand: whether they are on; she, and the place she is in; each need she has, hunger, tiredness and then her own, with its strength from 0 to 100, its step, and the speed it grows at, a ratio as near two speeds read as the slower; and the steps and the speeds, in order', async () => {
  const model = await startModelServer();
  const home = sweetHome(model);
  const wire = wireOf(await startDaemon(home));

  await worldOf(wire, 'juno');
  needsStood(home, 'the-yard', 'juno', {
    hunger: {strength: 47_100, ratio: 125},
    tiredness: {strength: 70_100, ratio: 50},
    'sweet-tooth': {strength: 90_100, ratio: 200, hours: 12},
  });

  expect(await wire.needs('juno')).toEqual({
    status: 'ok',
    on: true,
    her: {
      id: 'juno',
      displayName: 'Juno',
      place: 'kitchen',
      since: expect.any(String) as string,
    },
    where: {text: 'The Kitchen'},
    needs: [
      {
        id: 'hunger',
        name: 'Hunger',
        grows: 'Gets Hungry',
        icon: 'fork',
        tint: 'orange',
        strength: 47,
        step: 'a_little',
        speed: 'normally',
      },
      {
        id: 'tiredness',
        name: 'Tiredness',
        grows: 'Gets Tired',
        icon: 'moon',
        tint: 'indigo',
        strength: 70,
        step: 'strong',
        speed: 'slowly',
      },
      {
        id: 'sweet-tooth',
        name: 'Sweet Tooth',
        grows: 'Craves Sweets',
        icon: 'grid',
        tint: 'gray',
        strength: 90,
        step: 'very_strong',
        speed: 'very_quickly',
      },
    ],
    steps: [
      {id: 'quiet', name: 'Quiet', from: 0},
      {id: 'a_little', name: 'A Little', from: 40},
      {id: 'strong', name: 'Strong', from: 65},
      {id: 'very_strong', name: 'Very Strong', from: 85},
    ],
    speeds: [
      {id: 'slowly', name: 'Slowly'},
      {id: 'normally', name: 'Normally'},
      {id: 'quickly', name: 'Quickly'},
      {id: 'very_quickly', name: 'Very Quickly'},
    ],
  });
});

it("world.needs-set: the person switches her needs off and on, and sets the speed one grows at: each answer says so, as her world's file keeps it, and while they are off she is told nothing of them", async () => {
  const model = await startModelServer();
  const home = miraHome(model);
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'mira');
  const kept = () => worldFile(home, 'the-port', 'world.json');

  await worldOf(wire);
  needsStood(home, 'the-port', 'mira', {hunger: level(70_000)});
  expect(await wire.switchNeeds('mira', false)).toMatchObject({
    status: 'ok',
    on: false,
  });
  expect(kept()).toMatchObject({characters: {mira: {needs: {on: false}}}});

  model.answer(reply('Hi.'), reply('Hi again.'));
  await say('Hungry?', 'off');
  expect(systemLines(model.requests[0])).not.toContain('- You are hungry.');

  expect(await wire.switchNeeds('mira', true)).toMatchObject({
    status: 'ok',
    on: true,
  });
  await say('Hungry now?', 'on');
  expect(herself(model.requests[1])).toBe('- You are hungry.');

  expect(await wire.setNeedSpeed('mira', 'hunger', 'slowly')).toMatchObject({
    status: 'ok',
    needs: [{id: 'hunger', speed: 'slowly'}, {speed: 'normally'}],
  });
  expect(kept()).toMatchObject({
    characters: {mira: {needs: {on: true, levels: {hunger: {ratio: 50}}}}},
  });
});

it('world.needs-refused: her needs are refused plainly, read or set, for a character without them: one whose package says nothing of needs, and one whose package brings no world', async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(yardHome(model)));
  const noNeeds = {
    status: 'refused',
    reason: 'no_needs',
    message: 'She has no needs.',
  };

  expect(await wire.needs('juno')).toEqual(noNeeds);
  expect(await wire.switchNeeds('juno', false)).toEqual(noNeeds);
  expect(await wire.setNeedSpeed('juno', 'hunger', 'slowly')).toEqual(noNeeds);
  expect(await wire.needs('zeta')).toEqual({
    ...noNeeds,
    message: 'Zeta has no world.',
  });
});

it("world.view: in a fresh home a client reads Mira's world as it stands: its places in their order, each with the things her package brings in theirs, from the world itself and seen by nobody, Mira at its first place, an empty journal, the kinds a thing can be left as, and no plugin and no lore, as its package brings neither; with no translator between her and the person, each name is as her package wrote it and no model is asked", async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(miraHome(model)));
  const fromTheWorld = (name: string, icon: string, tint: string) => ({
    id: expect.any(String) as string,
    name: {text: name},
    icon,
    tint,
    from: {kind: 'world'},
    came: expect.any(String) as string,
    seen: [],
  });

  expect(await wire.world('mira')).toEqual({
    status: 'ok',
    id: 'the-port',
    name: {text: 'The Port'},
    places: [
      {
        id: 'flat',
        name: {text: 'The Flat'},
        icon: 'bed',
        tint: 'indigo',
        things: [
          fromTheWorld('Kitchen table', 'table', 'brown'),
          fromTheWorld('Tin of pencils', 'pencil', 'orange'),
          fromTheWorld('Teapot', 'cup', 'brown'),
          fromTheWorld('Bed', 'bed', 'indigo'),
          fromTheWorld('Bike', 'bike', 'teal'),
        ],
        comesWithWorld: true,
      },
      {
        id: 'studio',
        name: {text: 'The Studio'},
        icon: 'printer',
        tint: 'graphite',
        things: [
          fromTheWorld('Printing machines', 'printer', 'graphite'),
          fromTheWorld('Proofs', 'doc', 'gray'),
        ],
        comesWithWorld: true,
      },
      {
        id: 'bakery',
        name: {text: 'The Bakery'},
        icon: 'bread',
        tint: 'orange',
        things: [
          fromTheWorld('Counter', 'bag', 'brown'),
          fromTheWorld("Yesterday's bread", 'bread', 'orange'),
        ],
        comesWithWorld: true,
      },
    ],
    characters: [
      {
        id: 'mira',
        displayName: 'Mira',
        place: 'flat',
        since: expect.any(String) as string,
      },
    ],
    journal: [],
    kinds: [
      {id: 'gift', name: 'Gift', icon: 'gift', tint: 'pink', runsOut: false},
      {id: 'food', name: 'Food', icon: 'fork', tint: 'orange', runsOut: true},
      {id: 'drink', name: 'Drink', icon: 'cup', tint: 'brown', runsOut: true},
      {
        id: 'flower',
        name: 'Flower',
        icon: 'flower',
        tint: 'mint',
        runsOut: false,
      },
      {id: 'book', name: 'Book', icon: 'book', tint: 'indigo', runsOut: false},
      {
        id: 'clothing',
        name: 'Clothing',
        icon: 'shirt',
        tint: 'blue',
        runsOut: false,
      },
      {
        id: 'letter',
        name: 'Letter',
        icon: 'envelope',
        tint: 'teal',
        runsOut: false,
      },
      {id: 'other', name: 'Other', icon: 'grid', tint: 'gray', runsOut: false},
    ],
    plugins: [],
    lore: [],
  });
  expect(model.requests).toEqual([]);
});

it('world.left: the person leaves Mira a thing with a note, which is in the view from the person and seen by nobody, and nothing tells her: no moment of hers begins and nothing is sent to her; her next turn in the flat her note says it once, as not there before, with the note, and the view then says she has seen it; the turn after, her note says it as one of the things there', async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(miraHome(model)));
  const say = await converse(wire, 'mira');
  const honey = {
    id: expect.any(String) as string,
    name: {text: 'A jar of honey'},
    icon: 'fork',
    tint: 'orange',
    enough: {left: 1, of: 1},
    from: {kind: 'person'},
    came: expect.any(String) as string,
    note: {text: 'For your toast.'},
  };
  const left = await wire.leaveThing('mira', {
    name: 'A jar of honey',
    kind: 'food',
    place: 'flat',
    note: 'For your toast.',
  });
  const unseen = await worldOf(wire);

  expect(left).toEqual({status: 'ok', thing: {...honey, seen: []}});
  expect(thingsIn(unseen, 'flat').at(-1)).toEqual({...honey, seen: []});
  expect(unseen.journal).toEqual([
    {
      when: expect.any(String) as string,
      who: {kind: 'person'},
      what: 'left',
      place: {id: 'flat', name: {text: 'The Flat'}},
      thing: {
        id: thingsIn(unseen, 'flat').at(-1)?.id,
        name: {text: 'A jar of honey'},
      },
    },
  ]);

  model.answer(reply('Honey!'), reply('Not yet.'));
  await say('Look on the table.', 'look');

  expect(model.requests).toHaveLength(1);
  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Flat. Here: ${inTheFlat}; A jar of honey (food, 1 left), which was not here before, with a note: "For your toast.". ${fromTheFlat} ${how}`,
  );
  expect(thingsIn(await worldOf(wire), 'flat').at(-1)).toEqual({
    ...honey,
    seen: ['mira'],
  });

  await say('Did you try it?', 'try');

  expect(whereShe(model.requests[1])).toBe(
    `- You are in The Flat. Here: ${inTheFlat}; A jar of honey (food, 1 left). ${fromTheFlat} ${how}`,
  );
});

it('world.left-enough: the person leaves her food enough for a number of times, which the view gives with how many are left, and her using it takes one; a number of times for a thing of another kind is refused in a sentence', async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(miraHome(model)));
  const say = await converse(wire, 'mira');
  const biscuits = {name: 'Biscuits', kind: 'food', place: 'flat', enough: 3};

  expect(await wire.leaveThing('mira', {...biscuits, kind: 'flower'})).toEqual({
    status: 'refused',
    reason: 'invalid_enough',
    message: 'Only food and drink are enough for a number of times.',
  });
  expect(await wire.leaveThing('mira', biscuits)).toMatchObject({
    status: 'ok',
    thing: {name: {text: 'Biscuits'}, enough: {left: 3, of: 3}},
  });

  model.answer(calling(['world_use', {thing: 'biscuits'}]), reply('Crunchy.'));
  await say('Try one.', 'try');

  expect(thingsIn(await worldOf(wire), 'flat').at(-1)).toMatchObject({
    name: {text: 'Biscuits'},
    enough: {left: 2, of: 3},
  });
});

it('world.found: a thing the person left where she is not is nothing her note says; going there, the answer of her going says it is new and gives its note, which using it gives again, and the view says she has seen it', async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(miraHome(model)));
  const say = await converse(wire, 'mira');

  await wire.leaveThing('mira', {
    name: 'Tulips',
    kind: 'flower',
    place: 'studio',
    note: 'For the window.',
  });
  model.answer(
    calling(['world_go', {place: 'studio'}]),
    calling(['world_use', {thing: 'tulips'}]),
    reply('Tulips!'),
  );
  await say('Off to work?', 'work');

  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Flat. Here: ${inTheFlat}. ${fromTheFlat} ${how}`,
  );
  expect(toolResults(model.requests[2])).toEqual([
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.go',
      output: {
        place: {id: 'studio', name: 'The Studio'},
        here: [
          {name: 'Printing machines'},
          {name: 'Proofs'},
          {name: 'Tulips', new: true, note: 'For the window.'},
        ],
      },
    },
    {
      status: 'accepted',
      pluginId: 'world',
      toolName: 'world.use',
      output: {used: {name: 'Tulips', note: 'For the window.'}},
    },
  ]);
  expect(thingsIn(await worldOf(wire), 'studio').at(-1)?.seen).toEqual([
    'mira',
  ]);
});

it("world.removed: the person removes a thing of the world's own by its id: it is gone from the view and from what she is told, and the journal says the person removed it", async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(miraHome(model)));
  const say = await converse(wire, 'mira');
  const teapot = thingsIn(await worldOf(wire), 'flat').find(
    thing => thing.name.text === 'Teapot',
  );

  expect(await wire.removeThing('mira', teapot?.id ?? '')).toEqual({
    status: 'ok',
  });

  const after = await worldOf(wire);

  expect(thingsIn(after, 'flat').map(thing => thing.name.text)).toEqual([
    'Kitchen table',
    'Tin of pencils',
    'Bed',
    'Bike',
  ]);
  expect(after.journal).toEqual([
    {
      when: expect.any(String) as string,
      who: {kind: 'person'},
      what: 'removed',
      place: {id: 'flat', name: {text: 'The Flat'}},
      thing: {id: teapot?.id, name: {text: 'Teapot'}},
    },
  ]);

  model.answer(reply('Where did the teapot go?'));
  await say('Tea?', 'tea');

  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Flat. Here: Kitchen table; Tin of pencils; Bed; Bike. ${fromTheFlat} ${how}`,
  );
});

it('world.place-removed: the person removes a place her world did not come with by its id, with what is in it, which is refused in a sentence while anyone living there is in it, as one her world comes with is; removed, it is gone from the view with its things, the journal says the person removed it, the stream says her world changed, and nothing tells her: she is offered it no more, and going there by its name makes it anew, empty', async () => {
  const model = await startModelServer();
  const home = yardHome(model);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const say = await converse(wire, 'juno');
  const shed = join(home, 'world-data', 'the-yard', 'places', 'the-shed.json');

  model.answer(
    calling(['world_go', {place: 'The Shed'}], ['world_make', {name: 'Rake'}]),
    reply('A rake for the leaves.'),
    calling(['world_go', {place: 'kitchen'}]),
    reply('Back inside.'),
    calling(['world_go', {place: 'The Shed'}]),
    reply('Out again.'),
  );
  await say('Busy?', 'busy');

  expect(existsSync(shed)).toBe(true);
  expect(await wire.removePlace('juno', 'the-shed')).toEqual({
    status: 'refused',
    reason: 'someone_there',
    message: 'The Shed cannot be removed while Juno is there.',
  });
  expect(await wire.removePlace('juno', 'garden')).toEqual({
    status: 'refused',
    reason: 'comes_with_world',
    message: 'The Garden comes with her world and cannot be removed.',
  });

  await say('Coming in?', 'in');
  await events.next(frameOf('turn_completed', {clientMessageId: 'in'}));

  expect(await wire.removePlace('juno', 'the-shed')).toEqual({status: 'ok'});
  await events.next(frameOf('world_changed', {world: 'the-yard'}));

  const after = await worldOf(wire, 'juno');

  expect(after.places.map(held => held.id)).toEqual(['kitchen', 'garden']);
  expect(after.journal[0]).toEqual({
    when: expect.any(String) as string,
    who: {kind: 'person'},
    what: 'removed',
    place: {id: 'the-shed', name: {text: 'The Shed'}},
  });
  expect(existsSync(shed)).toBe(false);

  await say('Where to now?', 'off');

  expect(whereShe(model.requests[4])).toBe(
    `- You are in The Kitchen. Here: Kettle. From here you can go to The Garden ("garden"), or somewhere else. ${how}`,
  );
  expect(toolResults(model.requests[5]).at(-1)).toEqual({
    status: 'accepted',
    pluginId: 'world',
    toolName: 'world.go',
    output: {place: {id: 'the-shed', name: 'The Shed'}, here: []},
  });
});

it("world.changed: the stream says the world is to be read again, naming it, after each call of hers to its tools that came back accepted and each change of the person's, to it or to her needs, and after none that was refused", async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(miraHome(model));
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const say = await converse(wire, 'mira');
  const changed = frameOf('world_changed', {world: 'the-port'});

  expect(
    await wire.leaveThing('mira', {name: 'Jam', kind: 'jar', place: 'flat'}),
  ).toEqual({
    status: 'refused',
    reason: 'unknown_kind',
    message: 'There is no kind of thing "jar".',
  });
  expect(await wire.setNeedSpeed('mira', 'hunger', 'at once')).toEqual({
    status: 'refused',
    reason: 'unknown_speed',
    message: 'There is no speed "at once".',
  });

  model.answer(
    calling(['world_go', {place: 'bakery'}], ['world_use', {thing: 'Spoon'}]),
    calling(['world_make', {name: 'Toast', kind: 'food'}]),
    reply('Breakfast.'),
  );
  await say('Hungry?', 'hungry');

  const ended = await events.next(
    frameOf('turn_completed', {clientMessageId: 'hungry'}),
  );

  expect(
    events.frames.slice(0, events.frames.indexOf(ended)).filter(changed),
  ).toHaveLength(2);

  const jam = (await wire.leaveThing('mira', {
    name: 'Jam',
    kind: 'food',
    place: 'bakery',
  })) as {readonly thing: {readonly id: string}};

  await events.next(changed);
  expect(await wire.removeThing('mira', jam.thing.id)).toEqual({status: 'ok'});
  await events.next(changed);
  expect(await wire.switchNeeds('mira', false)).toMatchObject({
    status: 'ok',
    on: false,
  });
  await events.next(changed);
  expect(
    await wire.addPlugin('mira', pluginJs('tide', 'The Tide', '')),
  ).toEqual({status: 'ok', id: 'tide'});
  await events.next(changed);
  expect(await wire.removePlugin('mira', 'tide')).toEqual({status: 'ok'});
  await events.next(changed);
});

it('world.together: two characters whose packages name one world both live there, each told of the other while they are in one place, and not where she went; a thing the person leaves for one of them each is told is for her, and the view says so', async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(togetherHome(model)));
  const sayJuno = await converse(wire, 'juno');
  const sayNell = await converse(wire, 'nell');
  const fromTheKitchen =
    'From here you can go to The Garden ("garden"), or somewhere else.';

  expect(
    await wire.leaveThing('juno', {
      name: 'Honey',
      kind: 'food',
      place: 'kitchen',
      for: 'nell',
    }),
  ).toMatchObject({status: 'ok', thing: {name: {text: 'Honey'}, for: 'nell'}});
  expect(await whoIsWhere(wire, 'nell')).toEqual([
    'juno in kitchen',
    'nell in kitchen',
  ]);

  model.answer(
    calling(['world_go', {place: 'garden'}]),
    reply('Out in the garden.'),
    reply('Quiet here.'),
  );
  await sayNell('Where are you?', 'where');
  await sayJuno('Anyone about?', 'about');

  expect(whereShe(model.requests[0])).toBe(
    `- You are in The Kitchen. Here: Kettle; Honey (food, 1 left), for you, which was not here before. Juno is here with you. ${fromTheKitchen} ${how}`,
  );
  expect(whereShe(model.requests[2])).toBe(
    `- You are in The Kitchen. Here: Kettle; Honey (food, 1 left), for Nell, which was not here before. ${fromTheKitchen} ${how}`,
  );
  expect(await whoIsWhere(wire, 'juno')).toEqual([
    'juno in kitchen',
    'nell in garden',
  ]);
});

it("world.moved: Lives In offers the worlds that are here by name, her package's while none is chosen, and a character whose package names no world has none; given another world, she lives in it, and the one she left shows her no more, nor tells the one still there of her; given it again, she is where she was", async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(togetherHome(model)));
  const sayJuno = await converse(wire, 'juno');
  const sayNell = await converse(wire, 'nell');
  const nell = {scope: 'character', characterId: 'nell'} as const;

  model.answer(
    calling(['world_go', {place: 'garden'}]),
    reply('Out in the garden.'),
    calling(['world_go', {place: 'garden'}]),
    reply('Coming out.'),
    reply('Quiet here.'),
  );
  await sayNell('Where are you?', 'where');
  await sayJuno('Go and sit with her.', 'sit');

  expect(await hostField(wire, nell, 'livesIn')).toMatchObject({
    label: 'Lives In',
    suggestedValues: ['sevenlock', 'the-port', 'the-yard'],
    choices: {
      sevenlock: 'Sevenlock',
      'the-port': 'The Port',
      'the-yard': 'The Yard',
    },
    effective: {source: 'default', value: 'the-yard'},
  });
  expect(
    await hostField(wire, {scope: 'character', characterId: 'zeta'}, 'livesIn'),
  ).toBe(undefined);

  await saveConfig(wire, nell, {
    kind: 'set',
    path: 'project02.livesIn',
    value: 'the-port',
  });

  expect(await wire.world('nell')).toMatchObject({name: {text: 'The Port'}});
  expect(await whoIsWhere(wire, 'nell')).toContain('nell in flat');
  expect(await whoIsWhere(wire, 'juno')).toEqual(['juno in garden']);

  await sayJuno('Anyone about?', 'about');

  expect(whereShe(model.requests[4])).toBe(`${aloneInTheGarden} ${how}`);

  await saveConfig(wire, nell, {kind: 'unset', path: 'project02.livesIn'});

  expect(await whoIsWhere(wire, 'juno')).toEqual([
    'juno in garden',
    'nell in garden',
  ]);
});

it('world.switched-off: switched off, she is not in her world: her world and her needs are refused in a sentence, the stream says the world changed, and the one still there shows her no more nor is told of her; switched on again, she is where she was', async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(togetherHome(model));
  const wire = wireOf(daemon);
  const sayJuno = await converse(wire, 'juno');
  const sayNell = await converse(wire, 'nell');
  const enabled = (value: boolean) =>
    saveConfig(
      wire,
      {scope: 'character', characterId: 'nell'},
      {kind: 'set', path: 'project02.enabled', value},
    );
  const switchedOff = 'Nell is switched off.';

  model.answer(
    calling(['world_go', {place: 'garden'}]),
    reply('Out in the garden.'),
    calling(['world_go', {place: 'garden'}]),
    reply('Coming out.'),
    reply('Quiet here.'),
  );
  await sayNell('Where are you?', 'where');
  await sayJuno('Go and sit with her.', 'sit');

  const events = await openEvents(daemon);

  await enabled(false);
  await events.next(frameOf('world_changed', {world: 'the-yard'}));

  expect(await wire.world('nell')).toEqual({
    status: 'refused',
    reason: 'no_world',
    message: switchedOff,
  });
  expect(await wire.needs('nell')).toEqual({
    status: 'refused',
    reason: 'no_needs',
    message: switchedOff,
  });
  expect(await whoIsWhere(wire, 'juno')).toEqual(['juno in garden']);

  await sayJuno('Anyone about?', 'about');

  expect(whereShe(model.requests[4])).toBe(`${aloneInTheGarden} ${how}`);

  await enabled(true);

  expect(await whoIsWhere(wire, 'juno')).toEqual([
    'juno in garden',
    'nell in garden',
  ]);
});

it('world.refused: what is not done in a world is refused in a sentence: a character the daemon does not know, one whose package brings no world, a place or a thing the world does not hold, a thing for someone who does not live there, and a name that is not one line', async () => {
  const wire = wireOf(
    await startDaemon(
      createHome({
        characters: {
          juno: {
            'project02.character.json': characterJson('juno', 'Juno', {
              world: 'the-yard',
            }),
          },
          zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
        },
        worlds: yardPackage,
      }),
    ),
  );
  const kite = {name: 'Kite', kind: 'gift', place: 'garden'};
  const noWorld = {
    status: 'refused',
    reason: 'no_world',
    message: 'Zeta has no world.',
  };

  expect(await wire.world('nova')).toEqual({
    status: 'refused',
    reason: 'unknown_character',
    message:
      'Character "nova" was not found; the characters are juno, mira, wren, zeta.',
  });
  expect(await wire.world('zeta')).toEqual(noWorld);
  expect(await wire.leaveThing('zeta', kite)).toEqual(noWorld);
  expect(await wire.removeThing('zeta', 'kite')).toEqual(noWorld);
  expect(await wire.removePlace('zeta', 'garden')).toEqual(noWorld);
  expect(await wire.leaveThing('juno', {...kite, place: 'attic'})).toEqual({
    status: 'refused',
    reason: 'unknown_place',
    message: 'There is no place "attic" in The Yard.',
  });
  expect(await wire.leaveThing('juno', {...kite, for: 'zeta'})).toEqual({
    status: 'refused',
    reason: 'not_living_there',
    message: 'There is no character "zeta" living in The Yard.',
  });
  expect(
    await wire.leaveThing('juno', {...kite, name: 'A kite\nand string'}),
  ).toEqual({
    status: 'refused',
    reason: 'invalid_name',
    message: 'A name is one line of 1 to 128 characters.',
  });
  expect(await wire.removeThing('juno', 'kite')).toEqual({
    status: 'refused',
    reason: 'unknown_thing',
    message: 'There is no thing "kite" in The Yard.',
  });
  expect(await wire.removePlace('juno', 'attic')).toEqual({
    status: 'refused',
    reason: 'unknown_place',
    message: 'There is no place "attic" in The Yard.',
  });
});

/** The world Kana lives in, in her language: a room with a bed and tofu in it, and a café. */
const minato = {
  id: 'minato',
  name: '港町',
  places: [
    {
      id: 'heya',
      name: '部屋',
      icon: 'bed',
      tint: 'indigo',
      things: [{name: 'ベッド', icon: 'bed', tint: 'indigo'}, {name: 'Tofu'}],
    },
    {id: 'kissa', name: '喫茶店', icon: 'cup', tint: 'brown'},
  ],
};

/** What is known about Minato, in Kana's language: its café, and its tofu, which the world calls by its name in Latin letters. */
const minatoLore = {
  'kissa.md': passageMd(
    '喫茶店',
    ['喫茶店', 'コーヒー'],
    '喫茶店は港へ下りる坂の途中にある。\n\n朝は漁から戻った人たちでいっぱいになる。',
  ),
  'tofu.md': passageMd(
    'Tofu',
    ['Tofu'],
    '角の豆腐屋が毎朝作り、昼には売り切れる。',
  ),
};

/** The names of Kana's world in English, in the order a request lists the Japanese: the world's, then each place's and its things'. */
const inEnglish = completion(
  JSON.stringify(['The Harbour Town', 'The Room', 'Bed', 'Tofu', 'The Café']),
);

/** What the person leaves Kana, as they wrote it. */
const honey = {
  name: 'A jar of honey',
  kind: 'food',
  place: 'heya',
  note: 'For your toast.',
};

/** A request the translator's service refuses. */
const refused: Answer = {
  status: 400,
  body: {error: {message: 'No translations today.'}},
};

/** A home where Kana, whose package says she speaks Japanese, lives in Minato, which comes with its lore, and notes how one word of hers is put, answers through `model`, the person going by Sam and choosing no language of theirs; with the packages of `others`, by character id, and the yard's for them to live in. */
function kanaHome(
  model: ModelServer,
  others: Readonly<Record<string, Readonly<Record<string, string>>>> = {},
): string {
  return createHome({
    'config.json': configJson({
      project02: {...model.settings, userDisplayName: 'Sam'},
    }),
    characters: {
      kana: {
        'project02.character.json': characterJson('kana', 'Kana', {
          identity: {id: 'kana', displayName: 'Kana', language: 'ja'},
          translation: {words: [{hers: '喫茶店', shown: 'Café'}]},
          world: 'minato',
        }),
      },
      ...others,
    },
    worlds: {
      minato: {'project02.world.json': worldJson(minato), lore: minatoLore},
      ...yardPackage,
    },
  });
}

/** What Kana's translator is told when it puts words of her world into another language as `into` says, with `notes` on how some of her words are put. */
function wordsInstructions(into: string, notes: string): string {
  return [
    "You translate words of the world Kana lives in: names of places and of the things in them, notes left with things, and what Kana says she is doing. Sam and Kana write in different languages, and each reads the other's words through you. Neither of them sees you.",
    into,
    "Translate each of them whole and nothing else: add nothing, leave nothing out, explain nothing. Keep a note's line breaks, its emoji and its tone.",
    notes,
    'They come as a JSON array of strings. Answer with a JSON array of strings alone, the translation of each in the same order. If one is already in that language, give it back unchanged.',
  ].join('\n\n');
}

/** What the translator reads: the words, as a JSON array a line each. */
function wordsInput(words: readonly string[]): string {
  return `The words to translate:\n\n${JSON.stringify(words, null, 2)}`;
}

/** Whether a request was one of hers, which offers her tools, and not her translator's. */
function isHers(request: ModelRequest): boolean {
  return (request.body as {readonly tools?: unknown}).tools !== undefined;
}

it("world.translated-names: for a character who speaks another language than the person, a read gives each name her package wrote with the person's words for it, made in one request of her translator that lists them, each once, and kept with her world; a name that is the same in both has her words alone, and the next read asks nothing", async () => {
  const model = await startModelServer();
  const home = kanaHome(model);
  const wire = wireOf(await startDaemon(home));

  model.answer(inEnglish);

  const first = await worldOf(wire, 'kana');
  const second = await worldOf(wire, 'kana');

  expect(model.requests).toHaveLength(1);
  expect(messagesOf(model.requests[0])).toEqual([
    {
      role: 'system',
      content: wordsInstructions(
        'Put each of them into English.',
        'How some of her words are to be put. On the left what she writes, on the right how Sam is to read it, or what it means:\n- 喫茶店 → Café',
      ),
    },
    {
      role: 'user',
      content: wordsInput(['港町', '部屋', 'ベッド', 'Tofu', '喫茶店']),
    },
  ]);
  expect(first).toMatchObject({
    name: {text: '港町', translation: 'The Harbour Town'},
    places: [
      {
        id: 'heya',
        name: {text: '部屋', translation: 'The Room'},
        things: [
          {name: {text: 'ベッド', translation: 'Bed'}},
          {name: {text: 'Tofu'}},
        ],
      },
      {id: 'kissa', name: {text: '喫茶店', translation: 'The Café'}},
    ],
  });
  expect(thingsIn(first, 'heya')[1]?.name).toEqual({text: 'Tofu'});
  expect(second).toEqual(first);
  expect(worldFile(home, 'minato', 'world.json')).toMatchObject({
    translation: 'The Harbour Town',
    places: [{translation: 'The Room'}, {translation: 'The Café'}],
  });
});

it("world.doing-seen: what she says she is doing, and that she sleeps, reach her world's window: while her translator stands between her and the person, what she is doing and the journal's line that she started it come with their words for it, asked with her world's names in one request and kept with it; with none, in her words alone", async () => {
  const model = await startModelServer();
  const wire = wireOf(
    await startDaemon(
      kanaHome(model, {
        juno: {
          'project02.character.json': characterJson('juno', 'Juno', {
            world: 'the-yard',
          }),
        },
      }),
    ),
  );
  const sayKana = await converse(wire, 'kana');
  const sayJuno = await converse(wire, 'juno');
  const since = expect.any(String) as string;
  const reading = {text: '読書', translation: 'Reading'};

  model.answer(
    completion('何してる？'),
    calling(['world_do', {what: '読書'}]),
    reply('本を読んでる。'),
    completion('Reading a book.'),
    completion(
      JSON.stringify([
        'The Harbour Town',
        'The Room',
        'Bed',
        'Tofu',
        'The Café',
        'Reading',
      ]),
    ),
  );
  await sayKana('What are you up to?', 'up');

  const kana = await wire.world('kana');

  expect(messagesOf(model.requests[4]).at(-1)?.content).toContain(
    wordsInput(['港町', '部屋', 'ベッド', 'Tofu', '喫茶店', '読書']),
  );
  expect(kana).toMatchObject({
    characters: [{id: 'kana', doing: {what: reading, since}}],
    journal: [{what: 'started', doing: reading}],
  });
  expect(await wire.world('kana')).toEqual(kana);
  expect(model.requests).toHaveLength(5);

  model.answer(
    calling(['world_do', {what: 'Reading in the sun'}], ['world_sleep', {}]),
    reply('Night.'),
  );
  await sayJuno('Tired?', 'tired');

  const juno = (await wire.world('juno')) as {
    readonly characters: unknown;
    readonly journal: readonly {readonly doing?: unknown}[];
  };

  expect(juno.characters).toEqual([
    {
      id: 'juno',
      displayName: 'Juno',
      place: 'kitchen',
      since,
      asleepSince: since,
    },
  ]);
  expect(juno.journal.map(line => line.doing)).toEqual([
    undefined,
    {text: 'Reading in the sun'},
  ]);
});

it("world.translated-unread: a read whose names cannot be put into the person's language answers her world as her package wrote it, her maintenance note says why, and the next read asks again", async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(kanaHome(model));
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);

  model.answer(refused);

  const unread = await worldOf(wire, 'kana');

  expect(unread.name).toEqual({text: '港町'});
  expect(unread.places.map(place => place.name)).toEqual([
    {text: '部屋'},
    {text: '喫茶店'},
  ]);
  await events.next(
    frameOf('maintenance_failed', {
      characterId: 'kana',
      message:
        "Words in Kana's world were not translated: NVIDIA provider error: No translations today.",
    }),
  );

  model.answer(inEnglish);
  expect((await worldOf(wire, 'kana')).name).toEqual({
    text: '港町',
    translation: 'The Harbour Town',
  });
  expect(model.requests).toHaveLength(2);
});

it("world.translated-left: what the person leaves her is put into her language in one request of her translator before it is left, and her world keeps what they wrote beside it, which the view gives as both forms, as do the lines of the journal about it, even once it is removed; she is told of it in her words alone, and nothing she is sent names a translator or holds the person's words", async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(kanaHome(model)));
  const say = await converse(wire, 'kana');
  const both = {
    name: {text: 'ハチミツの瓶', written: 'A jar of honey'},
    note: {text: 'トーストにどうぞ。', written: 'For your toast.'},
  };

  model.answer(
    completion(JSON.stringify(['ハチミツの瓶', 'トーストにどうぞ。'])),
  );
  expect(await wire.leaveThing('kana', honey)).toEqual({
    status: 'ok',
    thing: {
      id: expect.any(String) as string,
      ...both,
      icon: 'fork',
      tint: 'orange',
      enough: {left: 1, of: 1},
      from: {kind: 'person'},
      came: expect.any(String) as string,
      seen: [],
    },
  });
  expect(messagesOf(model.requests[0])).toEqual([
    {
      role: 'system',
      content: wordsInstructions(
        'Put each of them into Kana\'s language, the one with the language tag "ja".',
        'Words Kana uses, and how each is put for Sam. Where what Sam wrote means one of them, write her word:\n- 喫茶店 → Café',
      ),
    },
    {role: 'user', content: wordsInput(['A jar of honey', 'For your toast.'])},
  ]);

  model.answer(
    completion('テーブルを見て。'),
    reply('ありがとう。'),
    completion('Thank you.'),
  );
  await say('Look on the table.', 'look');

  const hers = model.requests.filter(isHers);

  expect(hers).toHaveLength(1);
  expect(whereShe(hers[0])).toBe(
    `- You are in 部屋. Here: ベッド; Tofu; ハチミツの瓶 (food, 1 left), which was not here before, with a note: "トーストにどうぞ。". From here you can go to 喫茶店 ("kissa"), or somewhere else. ${how}`,
  );

  for (const request of hers) {
    expect(request.text).not.toMatch(/translat/iu);

    for (const written of [
      'Look on the table.',
      'A jar of honey',
      'For your toast.',
    ]) {
      expect(request.text).not.toContain(written);
    }
  }

  model.answer(inEnglish);

  const seen = await worldOf(wire, 'kana');

  expect(thingsIn(seen, 'heya').at(-1)).toMatchObject({
    ...both,
    seen: ['kana'],
  });

  const left = thingsIn(seen, 'heya').at(-1)?.id ?? '';
  const line = (what: string) => ({
    when: expect.any(String) as string,
    who: {kind: 'person'},
    what,
    place: {id: 'heya', name: {text: '部屋', translation: 'The Room'}},
    thing: {id: left, name: both.name},
  });

  expect(seen.journal).toEqual([line('left')]);
  expect(await wire.removeThing('kana', left)).toEqual({status: 'ok'});
  expect((await worldOf(wire, 'kana')).journal).toEqual([
    line('removed'),
    line('left'),
  ]);
  expect(model.requests.filter(request => !isHers(request))).toHaveLength(4);
});

it('world.not-translated: what the person leaves that cannot be put into her language is not left, and the person is told why in a sentence', async () => {
  const model = await startModelServer();
  const wire = wireOf(await startDaemon(kanaHome(model)));

  model.answer(refused);
  expect(await wire.leaveThing('kana', honey)).toEqual({
    status: 'refused',
    reason: 'not_translated',
    message:
      'It was not left, because it could not be put into her language: NVIDIA provider error: No translations today.',
  });

  model.answer(inEnglish);

  const world = await worldOf(wire, 'kana');

  expect(thingsIn(world, 'heya').map(thing => thing.name.text)).toEqual([
    'ベッド',
    'Tofu',
  ]);
  expect(world.journal).toEqual([]);
});

it("world.lore: a passage of her world's lore comes back to her whole, its paragraphs kept, as a memory of her own, when the person's line holds one of its words in any capitals, and her world's notes and what its plugins tell her are as they were; a line that holds its words only inside longer ones, or touches nothing, brings none, and a line that touches four brings the first three in her world's order; and her world as a client reads it holds its passages in that order, each by its name with its title, its words and its text", async () => {
  const model = await startModelServer();
  const wire = wireOf(
    await startDaemon(
      createHome({
        'config.json': configJson({project02: model.settings}),
        characters: {
          juno: {
            'project02.character.json': characterJson('juno', 'Juno', {
              world: 'the-yard',
            }),
          },
        },
        worlds: {
          'the-yard': {
            ...yardPackage['the-yard'],
            plugins: {'rain.js': rain},
            lore: yardLore,
          },
        },
      }),
    ),
  );
  const say = await converse(wire, 'juno');
  const bench = [
    '- Grandfather built the bench from the old barn door.',
    '',
    '  It wobbles if two sit at one end.',
  ];

  model.answer(
    reply('It does.'),
    reply('Mind the latch.'),
    reply('Morning.'),
    reply('All at once?'),
  );
  await say('Does the BENCH still wobble?', 'bench');
  await say('Then we went through the gateway.', 'inside');
  await say('Good morning!', 'nothing');
  await say('Kettle on, then the gate, the hens and the bench.', 'four');

  const [touched, inside, nothing, four] = model.requests;

  expect(whatCameBack(touched)).toEqual(bench);
  expect(whatSheRead(touched)).toEqual([
    '## world · rain',
    'It is raining on the yard.',
    'juno hears it in kitchen.',
  ]);
  expect(whereShe(touched)).toBe(
    `- You are in The Kitchen. Here: Kettle. From here you can go to The Garden ("garden"), or somewhere else. ${how}`,
  );
  expect(whatCameBack(inside)).toEqual([]);
  expect(whatCameBack(nothing)).toEqual([]);
  expect(whatCameBack(four)).toEqual([
    ...bench,
    '- The gate sticks in wet weather.',
    '- Three hens, each named after an aunt.',
  ]);
  expect(
    ((await wire.world('juno')) as {readonly lore: readonly unknown[]}).lore,
  ).toEqual([
    {
      name: 'bench',
      title: 'The Bench',
      words: ['bench'],
      text: 'Grandfather built the bench from the old barn door.\n\nIt wobbles if two sit at one end.',
    },
    {
      name: 'gate',
      title: 'The Gate',
      words: ['gate', 'latch'],
      text: 'The gate sticks in wet weather.',
    },
    {
      name: 'hens',
      title: 'The Hens',
      words: ['hen', 'hens', 'eggs'],
      text: 'Three hens, each named after an aunt.',
    },
    {
      name: 'kettle',
      title: 'The Kettle',
      words: ['kettle', 'tea'],
      text: 'The kettle whistles half a note flat.',
    },
  ]);
});

it("world.lore-translated: with her translator between them, a passage of her world's lore comes back to her for a word of the line as it reached her, in her language, and not for a word the person wrote", async () => {
  const model = await startModelServer();
  const say = await converse(
    wireOf(await startDaemon(kanaHome(model))),
    'kana',
  );

  model.answer(
    completion('喫茶店で豆腐を食べようか？'),
    reply('いいね、行こう。'),
    completion("Sounds good, let's go."),
  );
  await say('Shall we have tofu at the café?', 'cafe');

  const [hers] = model.requests.filter(isHers);

  expect(whatCameBack(hers)).toEqual([
    '- 喫茶店は港へ下りる坂の途中にある。',
    '',
    '  朝は漁から戻った人たちでいっぱいになる。',
  ]);
});
