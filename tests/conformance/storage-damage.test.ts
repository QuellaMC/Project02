import {
  appendFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import {join} from 'node:path';

import {expect, it} from 'vitest';

import {inspect, serve, startDaemon, type Daemon} from './harness/daemon.ts';
import {startEngineServer} from './harness/engine-server.ts';
import {frameOf, openEvents} from './harness/events.ts';
import {
  configJson,
  createHome,
  sessionLog,
  sessionRecords,
  snapshot,
} from './harness/home.ts';
import {
  calling,
  messagesOf,
  reply,
  startModelServer,
  toolResults,
} from './harness/model-server.ts';
import {
  conversationOf,
  converse,
  sender,
  wireOf,
  type Wire,
} from './harness/wire.ts';

const fixedReplies = {PROJECT02_TEST_PROVIDER: 'deterministic'};
// A window this small rotates the segment after every turn.
const rotatingEveryTurn = configJson({project02: {contextWindowTokens: 1}});
// A committed record no reader can take: whole JSON, but no record.
const damagedRecord = '{"eventId": "evt_torn"}\n';

/**
 * A stopped home where Mira's chat took two lines, one per session of her
 * turn log, which goes on in a third that holds only its continuation
 * record; later runs no longer rotate.
 */
async function threeSegments(): Promise<{
  readonly home: string;
  readonly conversationId: string;
  readonly segment: (n: number) => string;
}> {
  const home = createHome({'config.json': rotatingEveryTurn});
  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');

  await say('One.', 'one');
  await say('Two.', 'two');
  daemon.signal('SIGINT');
  await daemon.exit();
  writeFileSync(join(home, 'config.json'), configJson({}));

  return {
    home,
    conversationId,
    segment: n =>
      join(home, 'character-data', 'mira', 'turn-log', `mira.${String(n)}`),
  };
}

/** The texts of the messages Mira's session `session` committed. */
function committed(home: string, session: string): unknown[] {
  return sessionLog(home, 'mira', session)
    .filter(record => record['kind'] === 'visible_message_committed')
    .map(
      record =>
        (record['visibleMessage'] as {readonly text: string} | undefined)?.text,
    );
}

/** A line of the local user in the chat, answered as its turn ended. */
async function lineOn(
  wire: Wire,
  conversationId: string,
  text: string,
  clientMessageId: string,
): Promise<unknown> {
  const send = await sender(wire);

  return send({
    conversationId,
    text,
    source: 'web',
    clientMessageId,
  });
}

it("storage.torn-final-record: a log whose last line a crash cut short, her turn log's or her chat's, reads back without it and the next turn completes after it, and a plugin's store drops a torn or blank tail the same way", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const patch = async (mood: string) => {
    const daemon = await startDaemon(home);
    const wire = wireOf(daemon);
    const say = await converse(wire, 'mira');
    const {conversationId} = await conversationOf(wire, 'mira');

    model.answer(calling(['character_state_patch', {mood}]), reply(`${mood}.`));

    const outcome = await say(`Feeling ${mood}?`, mood);
    const history = await wire.history(conversationId);

    daemon.signal('SIGINT');
    await daemon.exit();

    return {outcome, history};
  };

  const {history} = (await patch('curious')) as {
    readonly history: {readonly conversationId: string};
  };
  const events = join(
    home,
    'character-data',
    'mira',
    'plugin-data',
    'character-state',
    'events.jsonl',
  );

  appendFileSync(
    join(
      home,
      'character-data',
      'mira',
      'turn-log',
      'mira.1',
      'raw-events.jsonl',
    ),
    '{"eventId":"evt_torn","kin',
  );
  appendFileSync(
    join(home, 'chats', history.conversationId, 'log.jsonl'),
    '{"kind":"message","n":3,"fr',
  );
  appendFileSync(events, '{"type":"character_state.pat');
  expect(await patch('playful')).toMatchObject({
    outcome: {status: 'completed'},
    history: {
      messages: [
        {text: 'Feeling curious?'},
        {text: 'curious.'},
        {text: 'Feeling playful?'},
        {text: 'playful.'},
      ],
    },
  });
  appendFileSync(events, '   ');
  expect(await patch('tired')).toMatchObject({
    outcome: {status: 'completed'},
    history: {messages: [{}, {}, {}, {}, {}, {text: 'tired.'}]},
  });
  expect(toolResults(model.requests.at(-1)).at(-1)).toMatchObject({
    output: {appliedChanges: [{before: 'playful', after: 'tired'}]},
  });
  expect(
    readFileSync(events, 'utf8')
      .trimEnd()
      .split('\n')
      .map(
        line =>
          (JSON.parse(line) as {readonly input: {readonly mood: string}}).input
            .mood,
      ),
  ).toEqual(['curious', 'playful', 'tired']);
});

it('storage.crash-open-turn-readable: a log a crash left in the middle of a turn, the line committed and no ending, reads back and the next turn completes after it; one left in the middle of a tool call reads back too', async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
    'character-data': {
      mira: {
        'config.json': configJson({
          plugins: {
            'reply-style': {enabled: true},
            'runtime.plugin': {enabled: true},
          },
        }),
      },
    },
  });
  const run = async () => {
    const daemon = await startDaemon(home);
    const wire = wireOf(daemon);
    const say = await converse(wire, 'mira');
    const {conversationId} = await conversationOf(wire, 'mira');
    const events = await openEvents(daemon);

    return {daemon, wire, say, conversationId, events};
  };
  const kill = async (daemon: Daemon, turn: Promise<unknown>) => {
    const broken = expect(turn).rejects.toThrow();

    daemon.signal('SIGKILL');
    await daemon.exit();
    await broken;
  };
  const first = await run();
  const log = () => sessionLog(home, 'mira', 'mira.1');
  const held = model.hold();
  const anyone = first.say('Anyone?', 'anyone');

  await held.arrived();
  await first.events.next(frameOf('chat_read'));
  await kill(first.daemon, anyone);
  expect(log().at(-1)).toMatchObject({
    kind: 'visible_message_committed',
    visibleMessage: {text: 'Anyone?'},
  });

  const second = await run();
  const {fingerprint} = (await second.wire.configView({
    scope: 'character',
    characterId: 'mira',
  })) as {readonly fingerprint: string};

  model.answer(
    reply('Here.'),
    calling([
      'runtime_plugin_config_update',
      {
        pluginId: 'reply-style',
        fieldName: 'tone',
        operation: 'set',
        value: 'warm',
        expectedFingerprint: fingerprint,
      },
    ]),
  );
  expect(await second.say('Hello again.', 'again')).toMatchObject({
    status: 'completed',
  });

  const warm = second.say('Be warm.', 'warm');

  await second.events.next(frameOf('confirmation_requested'));
  await kill(second.daemon, warm);
  expect(log().at(-1)).toMatchObject({kind: 'tool_call_started'});

  const third = await run();

  model.answer(reply('Still here.'));
  expect(await third.say('Still there?', 'still')).toMatchObject({
    status: 'completed',
  });
  await expect(third.wire.history(first.conversationId)).resolves.toMatchObject(
    {
      messages: [
        {text: 'Anyone?'},
        {text: 'Hello again.'},
        {text: 'Here.'},
        {text: 'Be warm.'},
        {text: 'Still there?'},
        {text: 'Still here.'},
      ],
    },
  );
  expect(
    log().filter(record => record['kind'] === 'runtime_turn_completed'),
  ).toHaveLength(2);
});

it('storage.catalog-torn-tail: a sessions catalog a crash cut off in its last row still names every session before the cut, and a last row without its newline is not read', async () => {
  const {home, conversationId, segment} = await threeSegments();
  const catalog = join(
    home,
    'character-data',
    'mira',
    'turn-log',
    'sessions.jsonl',
  );
  const [one = '', two = '', three = ''] = readFileSync(catalog, 'utf8')
    .trimEnd()
    .split('\n');

  // The crash came before the third segment's first record.
  rmSync(join(segment(3), 'raw-events.jsonl'));

  for (const [tail, id, text] of [
    [three.slice(0, three.length / 2), 'cut', 'Cut.'],
    [three, 'unterminated', 'Unterminated.'],
  ] as const) {
    writeFileSync(catalog, `${one}\n${two}\n${tail}`);

    const daemon = await startDaemon(home, fixedReplies);
    const wire = wireOf(daemon);

    await wire.start('mira');
    await expect(
      lineOn(wire, conversationId, text, id),
      id,
    ).resolves.toMatchObject({status: 'completed'});
    expect(committed(home, 'mira.2'), id).toContain(text);
    daemon.signal('SIGINT');
    await daemon.exit();
  }
});

it('storage.crash-residue-tolerated: residue an interrupted operation left is passed over: a session directory nothing names, a chat directory without its record, a cataloged continuation that holds no record, which is let go so that the session before it takes the next line, and an uncataloged session holding only a torn line, which the next rotation takes with the torn bytes gone', async () => {
  const {home, conversationId, segment} = await threeSegments();
  const catalog = join(
    home,
    'character-data',
    'mira',
    'turn-log',
    'sessions.jsonl',
  );

  mkdirSync(segment(9));
  mkdirSync(join(home, 'chats', 'conv_unfinished'));
  // The rotation into the third session was cut off before its first record.
  rmSync(join(segment(3), 'raw-events.jsonl'));

  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);

  await wire.start('mira');
  await expect(wire.open('mira')).resolves.toMatchObject({
    status: 'opened',
    conversationId,
  });
  await expect(wire.history('conv_unfinished')).resolves.toMatchObject({
    status: 'refused',
    reason: 'unknown_conversation',
  });
  await expect(
    lineOn(wire, conversationId, 'Three.', 'three'),
  ).resolves.toMatchObject({status: 'completed'});
  expect(committed(home, 'mira.2')).toContain('Three.');
  expect(readFileSync(catalog, 'utf8')).not.toContain('mira.3');
  daemon.signal('SIGINT');
  await daemon.exit();
  writeFileSync(join(home, 'config.json'), rotatingEveryTurn);
  mkdirSync(segment(3));
  writeFileSync(
    join(segment(3), 'raw-events.jsonl'),
    '{"eventId":"evt_torn","kin',
  );

  const rotating = wireOf(await startDaemon(home, fixedReplies));

  await rotating.start('mira');
  await expect(
    lineOn(rotating, conversationId, 'Four.', 'four'),
  ).resolves.toMatchObject({status: 'completed'});
  expect(sessionLog(home, 'mira', 'mira.3')).toMatchObject([
    {kind: 'session_continued'},
  ]);
  expect(readFileSync(catalog, 'utf8')).toContain('mira.3');
});

it('storage.damaged-record: damage that would lose her turn log is reported, never read as a shorter one: a session the catalog names that the disk lacks, or a catalog gone or empty while session directories hold records, fails her turns saying what is missing, the catalog left as it was', async () => {
  const {home: stopped, conversationId} = await threeSegments();
  const turnLog = join('character-data', 'mira', 'turn-log');
  const catalog = join(turnLog, 'sessions.jsonl');
  const damages = [
    [
      'is missing',
      (home: string) => {
        rmSync(join(home, turnLog, 'mira.1'), {recursive: true});
      },
    ],
    [
      'is missing or empty',
      (home: string) => {
        rmSync(join(home, catalog));
      },
    ],
    [
      'is missing or empty',
      (home: string) => {
        writeFileSync(join(home, catalog), '');
      },
    ],
  ] as const;

  for (const [said, damage] of damages) {
    const home = createHome();

    cpSync(stopped, home, {recursive: true});
    damage(home);

    const catalogOf = () =>
      existsSync(join(home, catalog))
        ? readFileSync(join(home, catalog), 'utf8')
        : undefined;
    const left = catalogOf();
    const daemon = await startDaemon(home, fixedReplies);
    const wire = wireOf(daemon);

    await wire.start('mira');
    await expect(
      lineOn(wire, conversationId, 'Three.', 'three'),
      said,
    ).resolves.toMatchObject({
      status: 'failed',
      message: expect.stringContaining(said) as string,
    });
    daemon.signal('SIGINT');
    await daemon.exit();
    expect(catalogOf(), said).toBe(left);
  }
});

it('storage.damaged-segment-tolerance: a committed line that is no record, in an older session or the current one, a sessions catalog row that is no session row, and a line of her chat that is no line are skipped and said: serve warns once on stderr as she starts past her chat, and once as her turn log opens past the rest, inspect --session warns of the lines and --sessions of the row, the character chats on, history reads every message around them, and a line posted before is still answered as posted already', async () => {
  const {home, conversationId, segment} = await threeSegments();
  const data = join(home, 'character-data', 'mira');
  const chatLog = join(home, 'chats', conversationId, 'log.jsonl');
  const current = 'mira.3';
  const damagedLine =
    readFileSync(chatLog, 'utf8').trimEnd().split('\n').length + 1;

  appendFileSync(join(segment(1), 'raw-events.jsonl'), damagedRecord);
  appendFileSync(join(segment(3), 'raw-events.jsonl'), damagedRecord);
  appendFileSync(
    join(data, 'turn-log', 'sessions.jsonl'),
    '{"session": "lost"}\n',
  );
  appendFileSync(chatLog, '{"kind": "message"}\n');

  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);

  expect(await wire.start('mira')).toMatchObject({character: {state: 'ready'}});
  await daemon.printedOnStderr(
    `mira: Skipped what could not be read, line ${String(damagedLine)} of chat ${conversationId}; the rest was read.`,
  );
  await expect(
    wire.turn({
      conversationId,
      text: 'One.',
      source: 'web',
      clientMessageId: 'one',
    }),
  ).resolves.toEqual({
    status: 'already_posted',
    messageId: `${conversationId}:message-1`,
  });
  await expect(
    lineOn(wire, conversationId, 'Three.', 'three'),
  ).resolves.toMatchObject({status: 'completed'});
  await daemon.printedOnStderr(
    `mira: Skipped what could not be read, line 4 of her sessions catalog and line 2 of session ${current}; the rest was read.`,
  );
  expect(
    daemon
      .stderr()
      .split('\n')
      .filter(line => line.includes('of chat')),
  ).toHaveLength(1);
  await expect(wire.history(conversationId)).resolves.toMatchObject({
    messages: [
      {text: 'One.'},
      {role: 'character'},
      {text: 'Two.'},
      {role: 'character'},
      {text: 'Three.'},
      {role: 'character'},
    ],
  });

  const session = inspect(['--store', home, '--session', current]);

  expect(await session.exit(), session.stderr()).toBe(0);
  expect(session.stderr()).toContain(
    `Warning: Skipped line 2 of session "${current}", which could not be read.`,
  );

  const sessions = inspect(['--store', home, '--sessions']);

  expect(await sessions.exit(), sessions.stderr()).toBe(0);
  expect(sessions.stderr()).toContain(
    'Warning: Skipped line 4 of the sessions catalog of "mira", which could not be read.',
  );
});

it("storage.plugin-store-damage: a plugin's damaged state is passed over and said, and her turns go on: a line of character-state's log that is no patch, met as the log is folded once its checkpoint is gone, is passed over and the turn's record says so, an event whose states disagree with its patch counts for its patch, and a checkpoint value with no words is folded anew from the log; while a memory document that is no document leaves the curated memory out of the prompt, memory.update is refused, and the document stays as it was", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const plugins = join(home, 'character-data', 'mira', 'plugin-data');
  const state = join(plugins, 'character-state');
  const events = join(state, 'events.jsonl');
  const checkpoint = join(state, 'checkpoint.json');
  const memory = join(plugins, 'character-memory', 'memory.json');
  const run = async (line: string, id: string) => {
    const daemon = await startDaemon(home);
    const say = await converse(wireOf(daemon), 'mira');
    const outcome = await say(line, id);

    daemon.signal('SIGINT');
    await daemon.exit();

    return outcome;
  };
  // What the last turn's record says of character-state's note.
  const noted = () =>
    (
      sessionRecords(home, 'mira', 'runtime_turn_completed').at(-1)?.[
        'runtimePluginEvidence'
      ] as
        | readonly {
            readonly pluginId: string;
            readonly evidenceKind: string;
            readonly status: string;
            readonly summary: string;
          }[]
        | undefined
    )?.find(
      entry =>
        entry.pluginId === 'character-state' &&
        entry.evidenceKind === 'before_role_model_call',
    );

  model.answer(
    calling(['character_state_patch', {mood: 'curious'}]),
    calling(['character_state_patch', {attention: 'focused'}]),
    calling([
      'memory_update',
      {operations: [{action: 'add', target: 'notes', text: 'Likes tea.'}]},
    ]),
    reply('Noted.'),
  );
  await run('Remember tea.', 'setup');

  const [first = '', second = ''] = readFileSync(events, 'utf8')
    .trimEnd()
    .split('\n');
  const kept = readFileSync(checkpoint, 'utf8');
  const disagreeing = JSON.parse(first) as {
    readonly after: Record<string, string>;
  };
  const wordless = JSON.parse(kept) as {
    readonly state: Record<string, {readonly value: string}>;
  };
  // The checkpoint first, while the log still holds the lines it counts,
  // so it is read and not merely outgrown.
  const damages = [
    [
      'a checkpoint value with no words',
      `${first}\n${second}\n`,
      JSON.stringify({
        ...wordless,
        state: {
          ...wordless.state,
          mood: {...wordless.state['mood'], value: ' '},
        },
      }),
      {status: 'accepted'},
    ],
    [
      'a line that is no patch',
      `${first}\n{"note": "hand-written"}\n${second}\n`,
      undefined,
      {
        status: 'degraded',
        summary: expect.stringContaining(
          'passing over 1 line(s) of events.jsonl',
        ) as string,
      },
    ],
    [
      'states that disagree with the patch',
      `${JSON.stringify({...disagreeing, after: {...disagreeing.after, mood: 'tired'}})}\n${second}\n`,
      undefined,
      {status: 'accepted'},
    ],
  ] as const;

  for (const [
    index,
    [damage, log, damagedCheckpoint, said],
  ] of damages.entries()) {
    writeFileSync(events, log);
    rmSync(checkpoint, {force: true});

    if (damagedCheckpoint !== undefined) {
      writeFileSync(checkpoint, damagedCheckpoint);
    }

    model.answer(reply('Fine.'));
    expect(
      await run('How are you?', `damaged-${String(index)}`),
      damage,
    ).toMatchObject({status: 'completed'});
    expect(
      messagesOf(model.requests.at(-1)).some(message =>
        /You last noted how you felt, [a-z0-9 ]+: "curious"\. You last noted where your attention was, [a-z0-9 ]+: "focused"\./.test(
          message.content ?? '',
        ),
      ),
      damage,
    ).toBe(true);
    expect(noted(), damage).toMatchObject(said);
  }

  writeFileSync(events, `${first}\n${second}\n`);
  writeFileSync(checkpoint, kept);
  writeFileSync(memory, '{"notes": [');
  model.answer(
    calling([
      'memory_update',
      {operations: [{action: 'add', target: 'notes', text: 'Likes coffee.'}]},
    ]),
    reply('Hm.'),
  );
  expect(await run('Remember coffee.', 'coffee')).toMatchObject({
    status: 'completed',
  });
  expect(
    messagesOf(model.requests.at(-2)).filter(
      message =>
        message.role === 'system' &&
        message.content?.includes('Likes tea.') === true,
    ),
  ).toEqual([]);
  expect(toolResults(model.requests.at(-1)).at(-1)).toMatchObject({
    status: 'rejected',
    reason: 'handler_failed',
  });
  expect(readFileSync(memory, 'utf8')).toBe('{"notes": [');
});

it('storage.memory-set-aside: her long-term memory that is no database is set aside whole under a name of its own, never deleted, and she goes on with an empty one, the person told once what became of it', async () => {
  const engine = await startEngineServer('Sam likes tea.');
  const home = createHome({
    'config.json': configJson({
      plugins: {
        mem0: {
          enabled: true,
          config: {
            backend: 'oss',
            ossLlmBaseUrl: `${engine.baseUrl}/v1`,
            ossLlmModel: 'extractor',
            ossEmbedderModel: 'embedder',
          },
        },
      },
    }),
    'character-data': {
      mira: {'plugin-data': {mem0: {'memory.sqlite': 'This is no database.'}}},
    },
  });
  const daemon = await startDaemon(home, fixedReplies);
  const events = await openEvents(daemon);
  const say = await converse(wireOf(daemon), 'mira');

  expect(await say('I like tea.', 'tea')).toMatchObject({status: 'completed'});

  const noted = await events.next(
    frameOf('maintenance_failed', {characterId: 'mira'}),
  );

  expect(await say('And coffee?', 'coffee')).toMatchObject({
    status: 'completed',
  });
  await events.next(frameOf('turn_completed', {clientMessageId: 'coffee'}));
  expect(JSON.parse(noted.data ?? '')).toMatchObject({
    message:
      'Her long-term memory could not be read, so it was set aside and she starts with an empty one; the old file is kept as memory.set-aside-1.sqlite.',
  });
  expect(events.frames.filter(frameOf('maintenance_failed'))).toHaveLength(1);
  expect(
    readFileSync(
      join(
        home,
        'character-data',
        'mira',
        'plugin-data',
        'mem0',
        'memory.set-aside-1.sqlite',
      ),
      'utf8',
    ),
  ).toBe('This is no database.');
});

it("storage.symlink-guards: storage behind a symbolic link is refused, never followed: the character-data, chats, character data and turn-log directories, a session or chat directory, a chat's log, the catalog, the overlay and a plugin store, nothing written where the link points; a chat refused so is left out, and said to her as she starts", async () => {
  const {home: stopped, conversationId} = await threeSegments();
  const data = join('character-data', 'mira');
  const chat = join('chats', conversationId);
  const linked = [
    join('character-data'),
    join('chats'),
    data,
    join(data, 'turn-log'),
    join(data, 'turn-log', 'mira.1'),
    chat,
    join(chat, 'log.jsonl'),
    join(data, 'turn-log', 'sessions.jsonl'),
    join(data, 'config.json'),
    join(data, 'plugin-data', 'character-state'),
  ];

  for (const path of linked) {
    const home = createHome();
    const elsewhere = createHome();

    cpSync(stopped, home, {recursive: true});
    renameSync(join(home, path), join(elsewhere, 'moved'));
    symlinkSync(join(elsewhere, 'moved'), join(home, path));

    const moved = snapshot(elsewhere);
    const run = serve(['--store', home, '--init'], fixedReplies);

    if (path === 'character-data' || path === 'chats') {
      expect(await run.exit(), path).toBe(1);
    } else {
      const daemon = {...run, ...(await run.address())};
      const wire = wireOf(daemon);
      const started = await wire.start('mira');

      if (path.startsWith('chats')) {
        expect(started, path).toMatchObject({
          character: {
            maintenance: {
              message: expect.stringContaining(
                `Left out chat ${conversationId}, which cannot be used: `,
              ) as string,
            },
          },
        });
      }

      await expect(
        lineOn(wire, conversationId, 'Through the link?', 'link'),
        path,
      ).resolves.not.toMatchObject({status: 'completed'});
      daemon.signal('SIGINT');
      await daemon.exit();
    }

    expect(snapshot(elsewhere), path).toEqual(moved);
  }
});

it("storage.finder-metadata: what other programs leave in a home, Finder metadata in her turn log, a file among the chats or a copy of a chat's directory beside it, or Finder metadata alone in a session directory a crash interrupted, breaks neither reading a conversation nor starting a fresh one", async () => {
  const {home, conversationId} = await threeSegments();
  const chats = join(home, 'chats');

  writeFileSync(
    join(home, 'character-data', 'mira', 'turn-log', '.DS_Store'),
    'Finder',
  );
  writeFileSync(join(chats, 'desktop.ini'), '[.ShellClassInfo]');
  cpSync(join(chats, conversationId), join(chats, `${conversationId} (1)`), {
    recursive: true,
  });

  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);

  expect(await wire.start('mira')).not.toHaveProperty('character.maintenance');
  await expect(conversationOf(wire, 'mira')).resolves.toMatchObject({
    conversationId,
  });
  await expect(wire.history(conversationId)).resolves.toMatchObject({
    status: 'ok',
  });
  await expect(
    lineOn(wire, conversationId, 'Three.', 'three'),
  ).resolves.toMatchObject({status: 'completed'});
  daemon.signal('SIGINT');
  await daemon.exit();

  const fresh = createHome();
  const first = await startDaemon(fresh, fixedReplies);

  await wireOf(first).start('mira');
  first.signal('SIGINT');
  await first.exit();

  const interrupted = join(
    fresh,
    'character-data',
    'mira',
    'turn-log',
    'mira.1',
  );

  mkdirSync(interrupted, {recursive: true});
  writeFileSync(join(interrupted, '.DS_Store'), 'Finder');

  const say = await converse(
    wireOf(await startDaemon(fresh, fixedReplies)),
    'mira',
  );

  expect(await say('Hello.', 'hello')).toMatchObject({status: 'completed'});
});
