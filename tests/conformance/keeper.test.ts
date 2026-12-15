import {readFileSync} from 'node:fs';
import {join} from 'node:path';

import {expect, it} from 'vitest';

import {startDaemon} from './harness/daemon.ts';
import {frameOf, openEvents, type Frame} from './harness/events.ts';
import {
  characterJson,
  configJson,
  createHome,
  worldJson,
} from './harness/home.ts';
import {
  calling,
  completion,
  finish,
  messagesOf,
  reply,
  startModelServer,
  systemLines,
  type Answer,
  type ModelRequest,
  type ModelServer,
} from './harness/model-server.ts';
import {converse, wireOf} from './harness/wire.ts';

/** A minute of her heartbeat, in milliseconds: a quarter of an hour passes in a second and a half. */
const shortened = {PROJECT02_TEST_DURATIONS: 'minute=100'};

/** An answer of nothing at all: no text, no call. */
const nothing: Answer = {chunks: [finish('stop')]};

/** How her note ends while she sleeps, naming what she goes, makes, uses and starts something with. */
const howAsleep =
  'To go, world.go; to make something where you are, world.make; to use something that is here, world.use; to say what you start doing, world.do. Any of them wakes you.';

/** The world Juno lives in: a kitchen with a kettle in it, and a garden with a bench. */
const yard = {
  id: 'the-yard',
  name: 'The Yard',
  places: [
    {id: 'kitchen', name: 'The Kitchen', things: [{name: 'Kettle'}]},
    {id: 'garden', name: 'The Garden', things: [{name: 'Bench'}]},
  ],
};

/** A home where Juno lives in the yard and answers through `model`, the person goes by Sam, her world keeper asks `model` too, and her heartbeat is as `heartbeat` says. */
function keptHome(model: ModelServer, heartbeat = 'off'): string {
  return createHome({
    'config.json': configJson({
      project02: {
        ...model.settings,
        userDisplayName: 'Sam',
        keeperProvider: 'nvidia',
      },
    }),
    characters: {
      juno: {
        'project02.character.json': characterJson('juno', 'Juno', {
          world: 'the-yard',
        }),
      },
    },
    worlds: {'the-yard': {'project02.world.json': worldJson(yard)}},
    'character-data': {
      juno: {'config.json': configJson({project02: {heartbeat}})},
    },
  });
}

/** What her world keeper is told it does and how it answers, for Juno and Sam. */
const instructions = [
  'You keep a world in step with what someone living in it says she does. Juno lives in a world of her own, and writes messages to Sam. You read the messages she just wrote and say what, by her own words, she is doing now or has just done in her world, so that her world shows it. Neither of them sees you.',
  'Only what her own messages say she does or did. Not what she plans, offers, wishes, remembers, imagines or asks about; not what Sam does; and not what her world already shows she did, which is listed for you. When you are not sure, leave it out. Most messages change nothing.',
  [
    'What she can do in her world, each as one JSON object:',
    '- she went to another place: {"do":"go","place":"the place\'s id, or a name for somewhere new"}',
    '- she made something where she is, and it stays there: {"do":"make","name":"what it is called","kind":"one of gift, food, drink, flower, book, clothing, letter, other","enough":3}, where "enough" is how many times it is enough for, 1 to 12, for food and drink only, and is left out otherwise',
    '- she used, ate or drank something that is where she is: {"do":"use","thing":"its name as listed"}',
    '- she started doing something: {"do":"start","what":"what, in a few words"}',
    '- she went to sleep: {"do":"sleep"}',
  ].join('\n'),
  'Write names and what she is doing in the language she writes in. Answer with a JSON array of these alone, in the order she did them: an empty array when her world stays as it is.',
].join('\n\n');

/** Her world keeper's answer: these deeds, as the JSON array it is asked for. */
function deeds(...done: readonly object[]): Answer {
  return completion(JSON.stringify(done));
}

/** What the journal of the yard says happened, in order. */
function journal(home: string): unknown[] {
  return readFileSync(
    join(home, 'world-data', 'the-yard', 'journal.jsonl'),
    'utf8',
  )
    .trimEnd()
    .split('\n')
    .map(line => JSON.parse(line) as unknown);
}

/** Where a request's note says she is, what is there and where else she can go. */
function whereShe(request: ModelRequest | undefined): string | undefined {
  return systemLines(request).find(line => line.startsWith('- You are in '));
}

function dataOf(frame: Frame): Record<string, unknown> {
  return JSON.parse(frame.data ?? '{}') as Record<string, unknown>;
}

it("keeper.keeps: a turn in which she did something in her world herself asks her world keeper nothing; once a turn in which she only wrote has ended, as the stream says first, it is asked once what her words say she did, reading her world as she left it, what she did there lately with her own going among it, the person's line for context and her message in her words; what it answers is done in her world as hers, its lines of the journal saying they were kept from her words and her own line not, the stream says her world changed, and her next turn's note finds her world so", async () => {
  const model = await startModelServer();
  const home = keptHome(model);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const say = await converse(wire, 'juno');

  model.answer(
    calling(['world_go', {place: 'garden'}]),
    reply('Out in the garden.'),
    reply('Made myself some tea out here. Going to bed now, goodnight.'),
  );

  const keeper = model.hold();

  // She went there herself, so the request after that turn's is her next turn's.
  await say('Where are you?', 'where');
  // Her turn's end is heard while the keeper's request is still held.
  await say('What are you up to?', 'up');

  const asked = await keeper.arrived();

  keeper.release(
    deeds({do: 'make', name: 'Tea', kind: 'drink', enough: 2}, {do: 'sleep'}),
  );
  await events.next(frameOf('turn_completed', {clientMessageId: 'up'}));
  await events.next(frameOf('world_changed', {world: 'the-yard'}));

  expect(messagesOf(asked)).toEqual([
    {role: 'system', content: instructions},
    {
      role: 'user',
      content: [
        'Her world now:',
        '',
        'She is in The Garden ("garden").',
        'Here: Bench (other).',
        'Other places: The Kitchen ("kitchen").',
        'She is awake.',
        '',
        'What she did there lately, oldest first:',
        '',
        '- Went to The Garden ("garden"), just now.',
        '',
        "Sam's message, for context only:",
        '',
        'What are you up to?',
        '',
        'The messages Juno just wrote:',
        '',
        'Made myself some tea out here. Going to bed now, goodnight.',
      ].join('\n'),
    },
  ]);
  expect(journal(home)).toEqual([
    {
      when: expect.any(String) as string,
      who: {character: 'juno'},
      what: 'went',
      place: {id: 'garden', name: 'The Garden'},
    },
    {
      when: expect.any(String) as string,
      who: {character: 'juno'},
      what: 'made',
      place: {id: 'garden', name: 'The Garden'},
      thing: {id: expect.any(String) as string, name: 'Tea'},
      kept: true,
    },
    {
      when: expect.any(String) as string,
      who: {character: 'juno'},
      what: 'went_to_sleep',
      place: {id: 'garden', name: 'The Garden'},
      kept: true,
    },
  ]);
  expect(await wire.world('juno')).toMatchObject({
    places: [
      {id: 'kitchen'},
      {
        id: 'garden',
        things: [
          {name: {text: 'Bench'}},
          {name: {text: 'Tea'}, from: {kind: 'character', id: 'juno'}},
        ],
      },
    ],
  });

  model.answer(reply('Mm.'), deeds());
  await say('Sleep well.', 'night');
  expect(whereShe(model.requests[4])).toBe(
    `- You are in The Garden. Here: Bench; Tea (drink, 2 left). From here you can go to The Kitchen ("kitchen"), or somewhere else. ${howAsleep}`,
  );
});

it('keeper.quiet: a moment of her own in which she sends nothing asks her world keeper nothing: the next request the model gets is her next moment', async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(keptHome(model, '15m'), shortened);

  model.answer(nothing);

  const next = model.hold();

  await converse(wireOf(daemon), 'juno');

  const moment = await next.arrived();

  expect(model.requests).toHaveLength(2);
  expect(messagesOf(moment).at(-1)).toMatchObject({
    role: 'user',
    content: expect.stringMatching(/^<time_of_your_own>\n/u) as string,
  });
});

it("keeper.failed: an answer of her world keeper's that is not the list asked for changes nothing in her world, her turn completed, and the person is told why in her maintenance note; a deed her world refuses ends the list, what came after it undone, and nothing is said of it", async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(keptHome(model));
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const say = await converse(wire, 'juno');

  model.answer(
    reply('Sipping my tea, then out to the garden.'),
    deeds({do: 'use', thing: 'Tea'}, {do: 'go', place: 'garden'}),
    reply('Still in the kitchen.'),
    completion('She stayed in the kitchen.'),
  );
  await say('Tea?', 'tea');
  expect(await say('Where are you now?', 'now')).toMatchObject({
    status: 'completed',
    committed: true,
  });

  const noted = await events.next(
    frameOf('maintenance_failed', {characterId: 'juno'}),
  );

  expect(dataOf(noted)['message']).toBe(
    "Juno's world was not kept in step with what she wrote: the AI service did not answer with what she did.",
  );
  expect(events.frames.filter(frameOf('maintenance_failed'))).toHaveLength(1);
  expect(await wire.world('juno')).toMatchObject({
    places: [
      {id: 'kitchen', things: [{name: {text: 'Kettle'}}]},
      {id: 'garden'},
    ],
    characters: [{id: 'juno', place: 'kitchen'}],
    journal: [],
  });
});
