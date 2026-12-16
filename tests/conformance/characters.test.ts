import {randomBytes} from 'node:crypto';
import {
  existsSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';

import {expect, it} from 'vitest';

import {afternoon, startDaemon} from './harness/daemon.ts';
import {frameOf, openEvents} from './harness/events.ts';
import {
  characterJson,
  configJson,
  createHome,
  passageMd,
  pluginJs,
  snapshot,
  worldJson,
  zipOf,
} from './harness/home.ts';
import {
  messagesOf,
  reply,
  startModelServer,
  whatCameBack,
  whatSheRead,
} from './harness/model-server.ts';
import {conversationOf, converse, saveConfig, wireOf} from './harness/wire.ts';

const fixedReplies = {PROJECT02_TEST_PROVIDER: 'deterministic'};

function descriptor(home: string, id: string): string {
  return join(home, 'characters', id, 'project02.character.json');
}

function overlayOf(home: string, id: string): unknown {
  return JSON.parse(
    readFileSync(join(home, 'character-data', id, 'config.json'), 'utf8'),
  );
}

/** The folder of Wren's description, as the app comes with it. */
const wrensDescription = fileURLToPath(
  new URL(
    '../../crates/p02-characters/packages/wren/description',
    import.meta.url,
  ),
);

/** A world with one place, as its package gives it. */
function worldOf(id: string, name: string, place: string): string {
  return worldJson({
    id,
    name,
    places: [{id: 'here', name: place, icon: 'house', tint: 'blue'}],
  });
}

it("characters.broken-package-diagnostic: a broken package, a character's or a world's, is reported at its path, saying what is wrong with it, while the other characters are served, each in her world, whether it comes with the app or its package is in the home", async () => {
  const home = createHome({
    characters: {
      broken: {'project02.character.json': '{not json'},
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
        }),
      },
    },
    worlds: {
      broken: {'project02.world.json': '{not json'},
      'the-yard': {
        'project02.world.json': worldOf('the-yard', 'The Yard', 'The Garden'),
      },
    },
  });
  const wire = wireOf(await startDaemon(home, fixedReplies));
  const notJson = expect.stringContaining('valid JSON') as string;

  expect(await wire.start('mira')).toMatchObject({
    character: {state: 'ready'},
  });
  expect(await wire.health()).toMatchObject({
    characters: [{id: 'juno'}, {id: 'mira'}, {id: 'wren'}],
    packages: {
      diagnostics: [
        {path: descriptor(home, 'broken'), message: notJson},
        {
          path: join(home, 'worlds', 'broken', 'project02.world.json'),
          message: notJson,
        },
      ],
    },
  });
  expect(await wire.world('juno')).toMatchObject({name: {text: 'The Yard'}});
  expect(await wire.world('mira')).toMatchObject({name: {text: 'The Port'}});
});

it('characters.package-discovery-symlinks: a package that is a link, its folder or its descriptor, is never read: it is reported at its own path and cannot be started, nothing of what the link names reaches the daemon, and the real package beside it is served', async () => {
  const outside = createHome({
    linked: {
      'project02.character.json': characterJson('linked', 'Kept Outside'),
    },
    'pointer.json': characterJson('pointer', 'Kept Outside'),
  });
  const home = createHome({
    characters: {
      zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
      pointer: {},
    },
  });

  symlinkSync(join(outside, 'linked'), join(home, 'characters', 'linked'));
  symlinkSync(join(outside, 'pointer.json'), descriptor(home, 'pointer'));

  const wire = wireOf(await startDaemon(home, fixedReplies));
  const health = await wire.health();

  expect(health).toMatchObject({
    characters: [{id: 'mira'}, {id: 'wren'}, {id: 'zeta'}],
    packages: {
      diagnostics: [
        {path: join(home, 'characters', 'linked')},
        {path: descriptor(home, 'pointer')},
      ],
    },
  });
  expect(JSON.stringify(health)).not.toContain('Kept Outside');

  for (const id of ['linked', 'pointer']) {
    expect(await wire.start(id), id).toMatchObject({
      status: 'refused',
      reason: 'unknown_character',
    });
  }
});

it("characters.package-folder: a package is a folder: her description's files follow her descriptor's sections, in the order of their names, in what the model is sent; health says who has a portrait, and her portrait is the picture in her folder, none for a character without one", async () => {
  const model = await startModelServer();
  const picture = Buffer.from([
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0xff,
  ]);
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      nova: {
        'project02.character.json': characterJson('nova', 'Nova'),
        description: {
          '02-the-lighthouse.md': 'You keep a lighthouse.\n',
          '01-the-sea.md': '\nYou were born by the sea.\n\n',
        },
        'portrait.png': picture,
      },
      zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
    },
  });
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'nova');
  const persona = [
    'You are Nova.',
    'You were born by the sea.',
    'You keep a lighthouse.',
  ];
  const sections = `${persona.join('\n\n')}\n\n`;

  model.answer(reply('Hello.'));
  await say('Hello?', 'hello');
  expect(
    messagesOf(model.requests[0])[0]?.content?.slice(0, sections.length),
  ).toBe(sections);

  const {characters} = (await wire.health()) as {
    readonly characters: readonly {
      readonly id: string;
      readonly portrait?: string;
    }[];
  };

  expect(characters.map(({id, portrait}) => ({id, portrait}))).toEqual([
    {id: 'mira', portrait: '2.2.0'},
    {id: 'nova', portrait: '1.0.0'},
    {id: 'wren', portrait: '1.0.0'},
    {id: 'zeta', portrait: undefined},
  ]);
  expect(await wire.portrait('nova')).toEqual({
    status: 'ok',
    mediaType: 'image/png',
    data: picture.toString('base64'),
  });
  expect(await wire.portrait('zeta')).toEqual({status: 'none'});
  expect(await wire.portrait('ghost')).toMatchObject({
    status: 'refused',
    reason: 'unknown_character',
  });
});

it('characters.package-version-upgrade: her first start and each new version of her package fill in only the settings she lacks, so what the person set on her screen, before her first start or after, stays', async () => {
  const home = createHome({
    characters: {
      nova: {
        'project02.character.json': characterJson('nova', 'Nova', {
          plugins: {config: {'reply-style': {tone: 'warm'}}},
        }),
      },
    },
    'character-data': {
      nova: {'config.json': configJson({project02: {enabled: false}})},
    },
  });
  const nova = {scope: 'character', characterId: 'nova'} as const;
  const first = await startDaemon(home, fixedReplies);
  const wire = wireOf(first);

  await saveConfig(wire, nova, {
    kind: 'set',
    path: 'project02.enabled',
    value: true,
  });
  expect(await wire.start('nova')).toMatchObject({
    character: {state: 'ready'},
  });
  expect(overlayOf(home, 'nova')).toEqual({
    version: 'project02.config.v2',
    project02: {enabled: true},
    plugins: {'reply-style': {config: {tone: 'warm'}}},
  });
  await saveConfig(wire, nova, {
    kind: 'section_field_set',
    namespace: 'plugins',
    id: 'reply-style',
    field: 'tone',
    value: 'playful',
  });
  first.signal('SIGINT');
  await first.exit();
  writeFileSync(
    descriptor(home, 'nova'),
    characterJson('nova', 'Nova', {
      meta: {version: '2.0.0'},
      plugins: {
        recommended: ['reply-style'],
        config: {'reply-style': {tone: 'formal', signoff: 'Upgraded.'}},
      },
    }),
  );
  expect(
    await wireOf(await startDaemon(home, fixedReplies)).start('nova'),
  ).toMatchObject({character: {state: 'ready'}});
  expect(overlayOf(home, 'nova')).toEqual({
    version: 'project02.config.v2',
    project02: {enabled: true},
    plugins: {
      'reply-style': {
        enabled: true,
        config: {tone: 'playful', signoff: 'Upgraded.'},
      },
    },
  });
});

it("characters.wren: Wren comes with the app switched off: in a new home she is there, off, with her portrait; switched on, she is sent her description in the order of her files, she is in the first place of Sevenlock, told the day it is there, the host's weekday in the year 212, her need of her own is among her needs, and her phone is a gift from the person; Sevenlock's Weather tells her how it is outside, and on a Wednesday its Barge that the Heron is due, as something she read; a line that touches none of Sevenlock's lore brings none of it back to her, and a line about the Heron brings back that passage whole, as a memory of her own; and the person's look finds Fishing's rod at the quay, and the eight passages of Sevenlock's lore in their order", async () => {
  const model = await startModelServer();
  const wire = wireOf(
    await startDaemon(
      createHome({
        'config.json': configJson({
          project02: {...model.settings, userDisplayName: 'Sam'},
        }),
      }),
    ),
  );

  expect(await wire.health()).toMatchObject({
    characters: [
      {id: 'mira', enabled: true},
      {
        id: 'wren',
        displayName: 'Wren',
        enabled: false,
        builtIn: true,
        state: 'not_started',
        portrait: '1.0.0',
      },
    ],
  });
  await saveConfig(
    wire,
    {scope: 'character', characterId: 'wren'},
    {kind: 'set', path: 'project02.enabled', value: true},
  );

  const say = await converse(wire, 'wren');
  const sections = readdirSync(wrensDescription)
    .sort()
    .map(name => readFileSync(join(wrensDescription, name), 'utf8').trim());
  const description = `${sections.join('\n\n')}\n\n`;
  const weekday = new Intl.DateTimeFormat('en-US', {
    weekday: 'long',
    timeZone: afternoon,
  }).format(new Date());

  model.answer(reply('Hello.'), reply('Not yet.'));
  await say('Hello?', 'hello');
  await say('Did the Heron come in today?', 'heron');

  const [hello, heron] = model.requests;
  const messages = messagesOf(hello);
  const runtime = messages.map(message => String(message.content)).join('\n');
  const [, told, day] =
    /\n- Today is ([A-Z][a-z]+day), March (\d+), 212\.\n/u.exec(runtime) ?? [];

  expect(messages[0]?.content?.slice(0, description.length)).toBe(description);
  expect(told, runtime).toBe(weekday);
  expect(Math.abs(Number(day) - 21), runtime).toBeLessThanOrEqual(3);
  expect(runtime).toContain(
    '\n- Your phone is a gift from Sam. You and Sam write to each other on it.',
  );
  expect(whatSheRead(hello)).toEqual([
    ...(weekday === 'Wednesday'
      ? ['## world · barge', 'The Heron is due tomorrow.']
      : []),
    '## world · weather',
    expect.stringMatching(/^[A-Z][^#]*\.$/u) as string,
  ]);
  expect(whatCameBack(hello)).toEqual([]);
  expect(whatCameBack(heron)).toEqual([
    '- The Heron is the packet barge, and under the Charter she has the water: every other boat on the stair gives way to the post. She is narrow and green, with a white band at the bow so that the keepers know her from a distance, and her horn is two long notes, which can be heard from the second lock.',
    '',
    '  She leaves Carrow on Tuesday, lies at the foot of the stair on Wednesday night, starts up at first light and ties up at the quay by the fourth lock in the middle of Thursday morning. The sack rides in the locked fore-cabin, and her pilot hands it up himself. She goes on to the top lock by evening, and on Friday at first light she comes back down and takes the outgoing post as she passes.',
    '',
    '  Ferrin has piloted her for nine years, and his mother before him. Besides the post she carries parcels, small goods for the market, and now and then a passenger on the deck bench, who is always cold.',
  ]);
  expect(await wire.world('wren')).toMatchObject({
    places: expect.arrayContaining([
      expect.objectContaining({
        id: 'quay',
        things: expect.arrayContaining([
          expect.objectContaining({
            name: {text: 'Fishing rod'},
            from: {kind: 'plugin', id: 'fishing', name: 'Fishing'},
          }),
        ]) as unknown,
      }),
    ]) as unknown,
    lore: [
      'The Canal Charter',
      'The Dead Drawer',
      'The Freeze',
      'The Heron',
      'The Hour Bell',
      'The Lower Reach',
      'The Seven Locks',
      'The Upper Water',
    ].map(title => ({title})),
  });
  expect(await wire.needs('wren')).toMatchObject({
    status: 'ok',
    her: {id: 'wren', place: 'loft'},
    where: {text: 'The Loft'},
    needs: expect.arrayContaining([
      expect.objectContaining({id: 'restless-feet', name: 'Restless Feet'}),
    ]) as unknown,
  });
});

it('characters.add-from-file: a file previews as who she is and what she comes with, and adding her while the daemon runs starts her; adding a new version of her restarts her from it; removing her takes her package and leaves her data, so adding her again brings her conversation back', async () => {
  const home = createHome();
  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const first = characterJson('nova', 'Nova', {
    identity: {
      id: 'nova',
      displayName: 'Nova',
      about: 'A quiet one, who notices things.',
    },
    plugins: {recommended: ['reply-style', 'teleport']},
  });
  const second = characterJson('nova', 'Nova Two', {meta: {version: '2.0.0'}});
  const ready = frameOf('state_changed', {characterId: 'nova', state: 'ready'});
  const stopped = frameOf('state_changed', {
    characterId: 'nova',
    state: 'stopped',
  });

  expect(await wire.previewCharacter(first)).toEqual({
    status: 'ok',
    id: 'nova',
    displayName: 'Nova',
    version: '1.0.0',
    about: 'A quiet one, who notices things.',
    comesWith: [
      {kind: 'plugin', id: 'character-memory', displayName: 'Notebook'},
      {kind: 'plugin', id: 'phone', displayName: 'Phone'},
      {kind: 'plugin', id: 'reply-style', displayName: 'Reply Style'},
      {kind: 'plugin', id: 'session-history', displayName: 'Look Back'},
      {kind: 'unknown', id: 'teleport'},
    ],
    installed: 'none',
    hasData: false,
  });
  expect(await wire.addCharacter(first)).toEqual({
    status: 'added',
    characterId: 'nova',
  });
  await events.next(ready);
  expect(await wire.health()).toMatchObject({
    characters: [
      {id: 'mira', builtIn: true},
      {id: 'nova', builtIn: false, state: 'ready'},
      {id: 'wren', builtIn: true},
    ],
  });

  const say = await converse(wire, 'nova');
  const reply = (speakerName: string) => ({
    status: 'completed',
    messages: [{}, {speakerId: 'nova', speakerName}],
  });

  expect(await say('Hello, Nova.', 'first')).toMatchObject(reply('Nova'));
  expect(await wire.previewCharacter(second)).toMatchObject({
    installed: 'other_version',
    hasData: true,
  });
  expect(await wire.addCharacter(second)).toEqual({
    status: 'updated',
    characterId: 'nova',
  });
  expect(await wire.previewCharacter(second)).toMatchObject({
    installed: 'same',
  });
  await events.next(stopped);
  await events.next(ready);
  expect(await say('Still you?', 'second')).toMatchObject(reply('Nova Two'));

  const {conversationId} = await conversationOf(wire, 'nova');

  expect(await wire.removeCharacter('nova')).toEqual({status: 'removed'});
  await events.next(stopped);
  expect(await wire.health()).toMatchObject({
    characters: [{id: 'mira'}, {id: 'wren'}],
  });
  expect(await wire.open('nova')).toMatchObject({
    status: 'refused',
    reason: 'character_unavailable',
  });
  expect(existsSync(join(home, 'characters', 'nova'))).toBe(false);
  expect(await wire.previewCharacter(second)).toMatchObject({
    installed: 'none',
    hasData: true,
  });
  expect(await wire.addCharacter(second)).toEqual({
    status: 'added',
    characterId: 'nova',
  });
  await wire.start('nova');
  expect(await conversationOf(wire, 'nova')).toMatchObject({conversationId});
  expect(await wire.history(conversationId)).toMatchObject({
    status: 'ok',
    messages: [
      {text: 'Hello, Nova.'},
      {speakerName: 'Nova'},
      {text: 'Still you?'},
      {speakerName: 'Nova Two'},
    ],
  });
});

it("characters.add-from-zip: her folder zipped as a file manager zips it, in one folder of the archive, previews with her portrait and adds her whole: her description's files follow her descriptor's sections in what the model is sent, and health and her portrait say she has one; a newer zip with fewer files leaves none of the old ones, and removing her takes her folder", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const folder = join(home, 'characters', 'nova');
  const listed = (path: string) => readdirSync(path).sort();
  // Larger than any message, as a portrait is.
  const picture = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    randomBytes(96 * 1024),
  ]);
  const portrait = {mediaType: 'image/png', data: picture.toString('base64')};
  const first = zipOf({
    nova: {
      'project02.character.json': characterJson('nova', 'Nova'),
      description: {
        '02-the-lighthouse.md': 'You keep a lighthouse.\n',
        '01-the-sea.md': 'You were born by the sea.\n',
      },
      'portrait.png': picture,
    },
    __MACOSX: {nova: {'._portrait.png': 'Finder'}},
  });
  const ready = frameOf('state_changed', {characterId: 'nova', state: 'ready'});
  const stopped = frameOf('state_changed', {
    characterId: 'nova',
    state: 'stopped',
  });

  expect(await wire.previewCharacter(first)).toMatchObject({
    status: 'ok',
    id: 'nova',
    installed: 'none',
    portrait,
  });
  expect(await wire.addCharacter(first)).toEqual({
    status: 'added',
    characterId: 'nova',
  });
  await events.next(ready);
  expect(listed(folder)).toEqual([
    'description',
    'portrait.png',
    'project02.character.json',
  ]);
  expect(listed(join(folder, 'description'))).toEqual([
    '01-the-sea.md',
    '02-the-lighthouse.md',
  ]);
  expect(readFileSync(join(folder, 'portrait.png'))).toEqual(picture);

  const say = await converse(wire, 'nova');
  const sections =
    'You are Nova.\n\nYou were born by the sea.\n\nYou keep a lighthouse.\n\n';

  model.answer(reply('Hello.'));
  await say('Hello?', 'hello');
  expect(
    messagesOf(model.requests[0])[0]?.content?.slice(0, sections.length),
  ).toBe(sections);
  expect(await wire.health()).toMatchObject({
    characters: [{id: 'mira'}, {id: 'nova', portrait: '1.0.0'}, {id: 'wren'}],
  });
  expect(await wire.portrait('nova')).toEqual({status: 'ok', ...portrait});

  const fewer = zipOf({
    'project02.character.json': characterJson('nova', 'Nova', {
      meta: {version: '2.0.0'},
    }),
    description: {'01-the-sea.md': 'You were born by the sea.\n'},
  });

  expect(await wire.addCharacter(fewer)).toEqual({
    status: 'updated',
    characterId: 'nova',
  });
  expect(listed(folder)).toEqual(['description', 'project02.character.json']);
  expect(listed(join(folder, 'description'))).toEqual(['01-the-sea.md']);
  expect(await wire.portrait('nova')).toEqual({status: 'none'});
  await events.next(stopped);
  await events.next(ready);
  expect(await wire.removeCharacter('nova')).toEqual({status: 'removed'});
  await events.next(stopped);
  expect(existsSync(folder)).toBe(false);
});

it("characters.add-with-her-world: a zip with her world beside her descriptor previews it as coming with her, with its plugins and what they may do and the titles of its lore in the order of their files' names, writing nothing, and adding her brings it into the home's worlds with its plugins and its lore as the zip holds them, never into her folder, and she lives in it, told what its plugin tells; removing her leaves it; a zip whose world is here already previews it as here, and adding her leaves that world as it is, given no plugin", async () => {
  const model = await startModelServer();
  const yard = worldOf('the-yard', 'The Yard', 'The Garden');
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
    worlds: {'the-yard': {'project02.world.json': yard}},
  });
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const sea = worldOf('the-sea', 'The Sea', 'The Lighthouse');
  const tide = pluginJs(
    'tide',
    'The Tide',
    "export function tells() { return ['The tide is in.']; }",
    {icon: 'waves', tint: 'teal'},
  );
  const lamp = passageMd(
    'The Lamp',
    ['lamp', 'the light'],
    'The lamp at the top of the lighthouse is lit at dusk and put out at dawn.',
  );
  const bay = passageMd(
    'The Bay',
    ['bay', 'the boats'],
    'The bay below the lighthouse is shallow, and the boats come in on the tide.',
  ).replaceAll('\n', '\r\n');
  const nova = zipOf({
    'project02.character.json': characterJson('nova', 'Nova', {
      world: 'the-sea',
    }),
    world: {
      'project02.world.json': sea,
      plugins: {'tide.js': tide},
      lore: {'02-the-bay.md': bay, '01-the-lamp.md': lamp},
    },
  });
  const juno = zipOf({
    'project02.character.json': characterJson('juno', 'Juno', {
      world: 'the-yard',
    }),
    world: {
      'project02.world.json': worldOf('the-yard', 'Another Yard', 'The Shed'),
      plugins: {'tide.js': tide},
    },
  });
  const worldFile = (id: string, file = 'project02.world.json') =>
    readFileSync(join(home, 'worlds', id, file), 'utf8');

  expect(await wire.previewCharacter(nova)).toMatchObject({
    status: 'ok',
    world: {
      id: 'the-sea',
      name: 'The Sea',
      places: [{name: 'The Lighthouse', icon: 'house', tint: 'blue'}],
      plugins: [{name: 'The Tide', icon: 'waves', tint: 'teal'}],
      pluginsMay: ['Keep its own data', 'Tell her what is happening there'],
      lore: ['The Lamp', 'The Bay'],
      standing: {status: 'comes_with_her'},
    },
  });
  expect(existsSync(join(home, 'worlds', 'the-sea'))).toBe(false);
  expect(await wire.addCharacter(nova)).toEqual({
    status: 'added',
    characterId: 'nova',
  });
  await events.next(
    frameOf('state_changed', {characterId: 'nova', state: 'ready'}),
  );
  expect(worldFile('the-sea')).toBe(sea);
  expect(worldFile('the-sea', join('plugins', 'tide.js'))).toBe(tide);
  expect(worldFile('the-sea', join('lore', '01-the-lamp.md'))).toBe(lamp);
  expect(worldFile('the-sea', join('lore', '02-the-bay.md'))).toBe(bay);
  expect(readdirSync(join(home, 'characters', 'nova'))).toEqual([
    'project02.character.json',
  ]);
  expect(await wire.world('nova')).toMatchObject({name: {text: 'The Sea'}});

  const say = await converse(wire, 'nova');

  model.answer(reply('Hello.'));
  await say('Hello?', 'hello');
  expect(whatSheRead(model.requests[0])).toEqual([
    '## world · tide',
    'The tide is in.',
  ]);
  expect(await wire.removeCharacter('nova')).toEqual({status: 'removed'});
  expect(worldFile('the-sea')).toBe(sea);

  expect(await wire.previewCharacter(juno)).toMatchObject({
    world: {
      id: 'the-yard',
      name: 'The Yard',
      places: [{name: 'The Garden'}],
      plugins: [],
      pluginsMay: [],
      standing: {status: 'already_here'},
    },
  });
  expect(await wire.addCharacter(juno)).toEqual({
    status: 'added',
    characterId: 'juno',
  });
  expect(worldFile('the-yard')).toBe(yard);
  expect(existsSync(join(home, 'worlds', 'the-yard', 'plugins'))).toBe(false);
});

it('characters.world-not-here: a character whose world is nowhere, her file bringing none, previews it as not here in a sentence and what she comes with without it, and, added, runs without one, the stream saying so plainly as she becomes ready, and her summary after', async () => {
  const lyra = characterJson('lyra', 'Lyra', {world: 'the-moon'});
  const daemon = await startDaemon(createHome(), fixedReplies);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const without =
    'Her world "the-moon" is not here, so she is running without World. Add her again from a character file that brings it, or give her another world to live in.';

  expect(await wire.previewCharacter(lyra)).toMatchObject({
    comesWith: [
      {kind: 'plugin', id: 'character-memory', displayName: 'Notebook'},
      {kind: 'plugin', id: 'phone', displayName: 'Phone'},
      {kind: 'plugin', id: 'session-history', displayName: 'Look Back'},
    ],
    world: {
      id: 'the-moon',
      name: 'the-moon',
      places: [],
      standing: {
        status: 'not_here',
        message:
          'Her world "the-moon" is not here, and this file does not bring it, so she will run without one.',
      },
    },
  });
  expect(await wire.addCharacter(lyra)).toMatchObject({status: 'added'});
  await events.next(
    frameOf('state_changed', {
      characterId: 'lyra',
      state: 'ready',
      diagnostic: without,
    }),
  );
  expect(await wire.start('lyra')).toMatchObject({
    character: {state: 'ready', diagnostic: without},
  });
  expect(await wire.world('lyra')).toEqual({
    status: 'refused',
    reason: 'no_world',
    message: 'Lyra has no world.',
  });
});

it('characters.add-remove-refusals: a file that is no character, one whose id differs from an installed one only in capital letters, one that brings a world other than hers, one whose world brings a plugin that does not run, one whose world brings a passage of lore that cannot be used, and one that comes with the app are refused and nothing is written; the character that comes with the app is not removed, nor one that is not here; and nothing is written or removed through a link', async () => {
  const home = createHome({
    characters: {
      nova: {'project02.character.json': characterJson('nova', 'Nova')},
    },
  });
  const wire = wireOf(await startDaemon(home, fixedReplies));
  const packages = snapshot(join(home, 'characters'));
  const anotherWorld = zipOf({
    'project02.character.json': characterJson('lyra', 'Lyra', {
      world: 'the-sea',
    }),
    world: {
      'project02.world.json': worldOf('the-yard', 'The Yard', 'The Garden'),
    },
  });
  const brokenPlugin = zipOf({
    'project02.character.json': characterJson('lyra', 'Lyra', {
      world: 'the-sea',
    }),
    world: {
      'project02.world.json': worldOf('the-sea', 'The Sea', 'The Lighthouse'),
      plugins: {'tide.js': 'export function tells( {'},
    },
  });
  const untitledPassage = zipOf({
    'project02.character.json': characterJson('lyra', 'Lyra', {
      world: 'the-sea',
    }),
    world: {
      'project02.world.json': worldOf('the-sea', 'The Sea', 'The Lighthouse'),
      lore: {'the-lamp.md': 'The lamp is lit at dusk.\n'},
    },
  });

  for (const offer of [wire.previewCharacter, wire.addCharacter]) {
    expect(await offer('{"name": "Nova"}')).toEqual({
      status: 'refused',
      reason: 'invalid',
      message: 'This file is not a character file this app can read.',
    });
    expect(await offer(characterJson('Nova', 'Nova Again'))).toMatchObject({
      status: 'refused',
      reason: 'invalid',
      message: expect.stringContaining('"nova"') as string,
    });
    expect(await offer(anotherWorld)).toEqual({
      status: 'refused',
      reason: 'invalid',
      message:
        'The world this file brings is not the one the character lives in.',
    });
    expect(await offer(brokenPlugin)).toEqual({
      status: 'refused',
      reason: 'invalid',
      message: expect.stringMatching(
        /^This file's world\/plugins\/tide\.js is not a plugin the app can use: the plugin does not run: it threw SyntaxError/u,
      ) as string,
    });
    expect(await offer(untitledPassage)).toEqual({
      status: 'refused',
      reason: 'invalid',
      message:
        'This file\'s world/lore/the-lamp.md is not a passage the app can use: its first line must be "# " and a title of 1 to 64 characters.',
    });
  }

  expect(
    await wire.previewCharacter(characterJson('mira', 'Mira Again')),
  ).toMatchObject({status: 'ok', installed: 'built_in'});
  expect(
    await wire.addCharacter(characterJson('mira', 'Mira Again')),
  ).toMatchObject({status: 'refused', reason: 'built_in'});
  expect(await wire.removeCharacter('mira')).toMatchObject({
    status: 'refused',
    reason: 'built_in',
  });

  expect(await wire.removeCharacter('ghost')).toMatchObject({
    status: 'refused',
    reason: 'unknown_character',
  });

  expect(snapshot(join(home, 'characters'))).toEqual(packages);
  expect(existsSync(join(home, 'worlds'))).toBe(false);

  const outside = createHome({
    zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
  });
  const linked = createHome();

  symlinkSync(outside, join(linked, 'characters'));

  const throughLink = wireOf(await startDaemon(linked, fixedReplies));
  const kept = snapshot(outside);
  const failed = {
    status: 'failed',
    message: expect.stringContaining(join(linked, 'characters')) as string,
  };

  expect(
    await throughLink.addCharacter(characterJson('lyra', 'Lyra')),
  ).toMatchObject(failed);
  expect(await throughLink.removeCharacter('zeta')).toMatchObject(failed);
  expect(snapshot(outside)).toEqual(kept);
});
