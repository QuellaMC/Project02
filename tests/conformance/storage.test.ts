import {createHash, randomUUID} from 'node:crypto';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import {basename, join} from 'node:path';
import {DatabaseSync} from 'node:sqlite';

import {expect, it, onTestFinished} from 'vitest';

import {serve, startDaemon} from './harness/daemon.ts';
import {frameOf, openEvents} from './harness/events.ts';
import {
  characterJson,
  chmod,
  configJson,
  createHome,
  sessionLog,
} from './harness/home.ts';
import {
  calling,
  content,
  finish,
  messagesOf,
  reply,
  startModelServer,
  toolCall,
  toolResults,
  undecided,
  usage,
} from './harness/model-server.ts';
import {conversationOf, converse, saveConfig, wireOf} from './harness/wire.ts';

const fixedReplies = {PROJECT02_TEST_PROVIDER: 'deterministic'};
// A window this small rotates the segment after every turn.
const rotatingEveryTurn = configJson({project02: {contextWindowTokens: 1}});

/** The stamp files in a lock directory, one beside each lock that is held, or was when its holder died. */
function stampFilesOf(locks: string): string[] {
  return readdirSync(locks).filter(name => name.endsWith('.owner.json'));
}

/**
 * The session writers a character's stamps name. Her plugins' files' locks
 * are stamped beside them, taken and let go around every turn, so while
 * her daemon runs only her writers' stamps stand still. A stamp is written
 * as a note: one met half written, or gone since it was listed, names no
 * holder, as a waiter reads it.
 */
function writersOf(locks: string): string[] {
  return stampFilesOf(locks)
    .flatMap(name => {
      try {
        return [
          (
            JSON.parse(readFileSync(join(locks, name), 'utf8')) as {
              readonly resourceKey: string;
            }
          ).resourceKey,
        ];
      } catch {
        return [];
      }
    })
    .filter(key => key.startsWith('session-writer:'))
    .sort();
}

/** A resource's lock file in a lock directory, and the stamp beside it. */
function lockOf(
  locks: string,
  resource: string,
): {readonly file: string; readonly stamp: string} {
  const name = createHash('sha256').update(resource).digest('hex');

  return {
    file: join(locks, `${name}.lock`),
    stamp: join(locks, `${name}.owner.json`),
  };
}

/** A file's text, or the names a directory holds. */
function contentsOf(path: string): string | string[] {
  return statSync(path).isDirectory()
    ? readdirSync(path)
    : readFileSync(path, 'utf8');
}

function catalogOf(home: string, characterId: string): string[] {
  return readFileSync(
    join(home, 'character-data', characterId, 'turn-log', 'sessions.jsonl'),
    'utf8',
  )
    .trimEnd()
    .split('\n')
    .map(row => (JSON.parse(row) as {readonly sessionId: string}).sessionId);
}

it("storage.layout: a character's history lives under character-data/<id>: her turn log, turn-log/, holding the sessions catalog and a directory per session <id>.N holding its raw events, and the locks; a chat lives at chats/<id>/, its record chat.json beside its log, log.jsonl", async () => {
  const home = createHome({'config.json': rotatingEveryTurn});
  const wire = wireOf(await startDaemon(home, fixedReplies));
  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');
  const data = join(home, 'character-data', 'mira');
  const turnLog = join(data, 'turn-log');
  const chat = join(home, 'chats', conversationId);
  const sessions = ['mira.1', 'mira.2'];

  await say('Hello.', 'hello');
  expect(readdirSync(data)).toEqual(
    expect.arrayContaining(['turn-log', '.locks']),
  );
  expect(catalogOf(home, 'mira')).toEqual(sessions);
  expect(readdirSync(turnLog).sort()).toEqual([...sessions, 'sessions.jsonl']);

  for (const session of sessions) {
    expect(readdirSync(join(turnLog, session)), session).toEqual([
      'raw-events.jsonl',
    ]);
  }

  expect(readdirSync(join(home, 'chats'))).toEqual([conversationId]);
  expect(readdirSync(chat).sort()).toEqual(['chat.json', 'log.jsonl']);
  expect(
    JSON.parse(readFileSync(join(chat, 'chat.json'), 'utf8')),
  ).toMatchObject({id: conversationId});
});

it("storage.per-character-isolation: each character's sessions and their writers' locks live in her own data directory, a lock file each with its holder's stamp beside it; after a clean stop the lock files stay where they are, no stamp is left, and the home's lock directory holds no session writer's lock", async () => {
  const home = createHome({
    characters: {
      zeta: {'project02.character.json': characterJson('zeta', 'Zeta')},
    },
  });
  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);
  const writers: string[] = [];

  for (const characterId of ['mira', 'zeta']) {
    const say = await converse(wire, characterId);
    const data = join(home, 'character-data', characterId);
    const session = `${characterId}.1`;
    const writer = `session-writer:${session}`;

    await say('Hello.', characterId);
    expect(readdirSync(join(data, 'turn-log')).sort(), characterId).toEqual(
      [session, 'sessions.jsonl'].sort(),
    );
    expect(writersOf(join(data, '.locks')), characterId).toEqual([writer]);
    writers.push(lockOf(join(data, '.locks'), writer).file);
  }

  daemon.signal('SIGINT');
  await daemon.exit();

  for (const characterId of ['mira', 'zeta']) {
    expect(
      stampFilesOf(join(home, 'character-data', characterId, '.locks')),
      characterId,
    ).toEqual([]);
  }

  expect(writers.filter(file => existsSync(file))).toEqual(writers);
  expect(
    readdirSync(join(home, '.locks')).filter(name =>
      writers.some(file => basename(file) === name),
    ),
  ).toEqual([]);
});

it("storage.chat-record: a chat's record names its members, the character before the person, and the next open finds it again whatever order they were written in", async () => {
  const home = createHome();
  const first = await startDaemon(home, fixedReplies);
  const {conversationId} = await conversationOf(wireOf(first), 'mira');
  const record = join(home, 'chats', conversationId, 'chat.json');
  const written = JSON.parse(readFileSync(record, 'utf8')) as {
    readonly members: readonly {
      readonly kind: string;
      readonly id: string;
    }[];
  };

  expect(written.members.map(({kind, id}) => [kind, id])).toEqual([
    ['character', 'mira'],
    ['user', 'local-user'],
  ]);
  first.signal('SIGINT');
  await first.exit();
  writeFileSync(
    record,
    JSON.stringify({...written, members: [...written.members].reverse()}),
  );

  const wire = wireOf(await startDaemon(home, fixedReplies));

  await expect(wire.open('mira')).resolves.toMatchObject({
    status: 'opened',
    conversationId,
  });
  expect(readdirSync(join(home, 'chats'))).toEqual([conversationId]);
});

it('storage.session-segments: her turn log is sessions mira.1, mira.2, … made in order; only the newest goes on, and the first is never made again over its records', async () => {
  const home = createHome({'config.json': rotatingEveryTurn});
  const first = await startDaemon(home, fixedReplies);
  const say = await converse(wireOf(first), 'mira');
  const turnLog = join(home, 'character-data', 'mira', 'turn-log');
  const segmentLog = (segment: number) =>
    join(turnLog, `mira.${String(segment)}`, 'raw-events.jsonl');

  await say('One.', 'one');

  const closed = readFileSync(segmentLog(1), 'utf8');

  expect(await say('Two.', 'two')).toMatchObject({status: 'completed'});
  expect(readFileSync(segmentLog(1), 'utf8')).toBe(closed);
  expect(catalogOf(home, 'mira')).toEqual(['mira.1', 'mira.2', 'mira.3']);
  first.signal('SIGINT');
  await first.exit();

  const catalog = join(turnLog, 'sessions.jsonl');

  rmSync(catalog);

  const sayAgain = await converse(
    wireOf(await startDaemon(home, fixedReplies)),
    'mira',
  );

  expect(await sayAgain('Three.', 'three')).toMatchObject({
    status: 'failed',
    message: expect.stringContaining('sessions.jsonl') as string,
  });
  expect(readFileSync(segmentLog(1), 'utf8')).toBe(closed);
  expect(existsSync(catalog)).toBe(false);
});

it("storage.continuation: once its history outgrows the window the conversation goes on silently in the next session: the catalog names both, the new one opens with a continuation record, and the old one's writer lease is released", async () => {
  const home = createHome({'config.json': rotatingEveryTurn});
  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const events = await openEvents(daemon);

  await say('Hello.', 'hello');
  expect(catalogOf(home, 'mira')).toEqual(['mira.1', 'mira.2']);
  expect(sessionLog(home, 'mira', 'mira.2')).toMatchObject([
    {kind: 'session_continued', continuedFrom: {sessionId: 'mira.1'}},
  ]);
  expect(writersOf(join(home, 'character-data', 'mira', '.locks'))).toEqual([
    'session-writer:mira.2',
  ]);
  await say('Still there?', 'still');
  await events.next(frameOf('turn_completed', {clientMessageId: 'still'}));
  expect(new Set(events.frames.map(frame => frame.event))).toEqual(
    new Set([
      'ready',
      'chat_message',
      'chat_read',
      'chat_changed',
      'turn_running',
      'turn_completed',
    ]),
  );
});

it('storage.continuation-writer-failure: a rotation whose new session cannot be given its writer leaves no row of that session, so the thread stays where it was and the next completed turn rotates from there without a restart', async () => {
  const home = createHome({'config.json': rotatingEveryTurn});
  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const data = join(home, 'character-data', 'mira');
  const locks = join(data, '.locks');
  const segments = (...numbers: number[]) =>
    numbers.map(segment => `mira.${String(segment)}`);
  let failure: string | undefined;

  // The first rotation makes the lock file of every lock the next one
  // takes but its new session's writer's, which the locks directory,
  // taking no new file, then refuses.
  await say('One.', 'one');

  const events = await openEvents(daemon);

  chmod(locks, 0o555);

  try {
    expect(await say('Two.', 'two')).toMatchObject({status: 'completed'});
    failure = (
      await events.next(frameOf('maintenance_failed', {characterId: 'mira'}))
    ).data;
  } finally {
    chmod(locks, 0o755);
  }

  expect(failure).toContain(
    basename(lockOf(locks, 'session-writer:mira.3').file),
  );
  expect(catalogOf(home, 'mira')).toEqual(segments(1, 2));
  expect(await say('Three.', 'three')).toMatchObject({status: 'completed'});
  expect(catalogOf(home, 'mira')).toEqual(segments(1, 2, 3));
  expect(sessionLog(home, 'mira', 'mira.3')).toMatchObject([
    {kind: 'session_continued', continuedFrom: {sessionId: 'mira.2'}},
  ]);
});

it('storage.round-records: each model round is its own role_model_round record of what the model wrote, how its answer ended, the tokens it took and the verdict on it, and never the prompt, named by number by its tool calls and by the terminal record; the same tool in two turns gets two call ids, and a later refusal keeps the accepted call and its evidence', async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'mira');

  model.answer(
    calling(['character_state_patch', {mood: 'curious'}]),
    {
      chunks: [
        ...content('Curious now.'),
        finish('stop'),
        usage({prompt_tokens: 1200, completion_tokens: 3}),
      ],
    },
    calling(['character_state_patch', {mood: 'playful'}]),
    ...undecided(99),
  );
  await say('How do you feel?', 'feel');
  await say('And now?', 'now');

  const records = sessionLog(home, 'mira', 'mira.1');
  const [completed, refused] = [
    ...new Set(records.map(record => record['eventId'])),
  ].map(eventId => records.filter(record => record['eventId'] === eventId));
  const ofKind = (turn: typeof records | undefined, kind: string) =>
    (turn ?? []).filter(record => record['kind'] === kind);
  const [firstCall] = ofKind(completed, 'tool_call_started');
  const [secondCall] = ofKind(refused, 'tool_call_started');
  const turn = {
    eventId: completed?.[0]?.['eventId'],
    traceId: completed?.[0]?.['traceId'],
    createdAt: completed?.[0]?.['createdAt'],
    kind: 'role_model_round',
  };
  const patch = {name: 'character_state.patch', input: {mood: 'curious'}};

  expect(ofKind(completed, 'role_model_round')).toEqual([
    {
      ...turn,
      round: 1,
      output: {toolCalls: [patch]},
      finishReason: 'tool_calls',
      result: {status: 'accepted', decision: {toolCalls: [patch]}},
    },
    {
      ...turn,
      round: 2,
      output: {toolCalls: [], text: 'Curious now.'},
      finishReason: 'stop',
      usage: {promptTokens: 1200, completionTokens: 3},
      result: {
        status: 'accepted',
        decision: {
          toolCalls: [{name: 'visible_reply', input: {text: 'Curious now.'}}],
        },
      },
    },
  ]);
  expect(firstCall).toMatchObject({
    round: 1,
    toolName: 'character_state.patch',
    toolPluginId: 'character-state',
  });
  expect(ofKind(completed, 'tool_call_finished')).toMatchObject([
    {round: 1, toolCallId: firstCall?.['toolCallId']},
  ]);
  expect(ofKind(completed, 'runtime_turn_completed')).toMatchObject([
    {round: 2},
  ]);
  expect(secondCall?.['toolCallId']).not.toBe(firstCall?.['toolCallId']);
  expect(ofKind(refused, 'tool_call_finished')).toMatchObject([
    {round: 1, toolCallId: secondCall?.['toolCallId']},
  ]);
  expect(ofKind(refused, 'runtime_turn_rejected')).toMatchObject([
    {
      reason: 'malformed_output',
      runtimePluginEvidence: expect.arrayContaining([
        expect.objectContaining({
          pluginId: 'character-state',
          evidenceKind: 'tool_invocation',
          status: 'accepted',
        }),
      ]) as unknown[],
    },
  ]);
});

it("storage.old-shape-left: in a home an earlier build left, its conversation, her sessions beside their catalog, her taken lines, a line waiting in her inbox, the read Messages kept on her phone and the checkpoint of her state beside her log, her chats start empty and her state is what her log holds: every old file stays byte for byte, the waiting line is never answered, and the person's first line makes a new chat, which she answers", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const first = await startDaemon(home);

  await wireOf(first).start('mira');
  first.signal('SIGINT');
  await first.exit();

  // Each file as the earlier build wrote it.
  const data = join(home, 'character-data', 'mira');
  const old = 'conv_old';
  const at = '2026-10-21T09:00:00.000Z';
  const line = (record: object) => `${JSON.stringify(record)}\n`;
  const said = (n: number, role: string, speakerId: string, text: string) => ({
    id: `${old}.1:message-${String(n)}`,
    role,
    speakerId,
    speakerName: role === 'user' ? 'You' : 'Mira',
    text,
    sentAt: at,
  });
  const turn = {eventId: 'evt_1', traceId: 'trace_1', createdAt: at};
  const left = new Map([
    [
      join(home, 'conversations', old, 'conversation.json'),
      JSON.stringify({
        id: old,
        participants: [
          {kind: 'character', id: 'mira'},
          {kind: 'user', id: 'local-user'},
        ],
        createdAt: at,
      }),
    ],
    [
      join(data, 'sessions.jsonl'),
      line({sessionId: `${old}.1`, createdAt: at}),
    ],
    [
      join(data, 'sessions', `${old}.1`, 'raw-events.jsonl'),
      [
        line({
          ...turn,
          kind: 'runtime_event_received',
          payloadSummary: {
            rawInput: 'Tea?',
            normalizedCurrentUserMessage: 'Tea?',
          },
        }),
        line({
          ...turn,
          kind: 'visible_message_committed',
          visibleMessageIds: [`${old}.1:message-1`],
          visibleMessage: said(1, 'user', 'local-user', 'Tea?'),
          source: 'web',
          clientMessageId: 'tea',
        }),
        line({
          ...turn,
          kind: 'visible_message_committed',
          visibleMessageIds: [`${old}.1:message-2`],
          visibleMessage: said(2, 'character', 'mira', 'Tea, always.'),
          app: 'messages',
          round: 1,
        }),
      ].join(''),
    ],
    [
      join(data, 'taken-lines', `${old}.json`),
      JSON.stringify({segments: {1: {tea: `${old}.1:message-1`}}}),
    ],
    [
      join(data, 'inbox.jsonl'),
      line({
        conversationId: old,
        source: 'web',
        clientMessageId: 'waiting',
        text: 'Still there?',
        sentAt: at,
      }),
    ],
    [
      join(data, 'plugin-data', 'phone', 'apps', 'messages.json'),
      JSON.stringify({
        storage: {read: {message: `${old}.1:message-2`, at}},
        rings: [],
      }),
    ],
    [
      join(data, 'plugin-data', 'character-state', 'events.jsonl'),
      [
        line({
          eventId: 'evt_1',
          callId: 'call_1',
          at,
          input: {mood: 'curious'},
          before: {},
          after: {mood: 'curious'},
        }),
        line({
          eventId: 'evt_2',
          callId: 'call_2',
          at,
          input: {attention: 'focused'},
          before: {mood: 'curious'},
          after: {mood: 'curious', attention: 'focused'},
        }),
      ].join(''),
    ],
    [
      // A line behind her log, as a crash between its two writes left it.
      join(data, 'plugin-data', 'character-state', 'checkpoint.json'),
      JSON.stringify({
        version: 2,
        logLines: 1,
        state: {mood: {value: 'curious', at}},
      }),
    ],
  ]);

  for (const [path, bytes] of left) {
    mkdirSync(join(path, '..'), {recursive: true});
    writeFileSync(path, bytes);
  }

  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');

  expect(conversationId).not.toBe(old);
  await expect(wire.history(conversationId)).resolves.toMatchObject({
    messages: [],
  });
  model.answer(reply('Hello again.'));
  expect(await say('Hello?', 'hello')).toMatchObject({
    status: 'completed',
    conversationId,
    messages: [
      {messageId: `${conversationId}:message-1`},
      {messageId: `${conversationId}:message-2`, text: 'Hello again.'},
    ],
  });
  expect(
    messagesOf(model.requests[0]).some(
      message =>
        message.role === 'system' &&
        /You last noted how you felt, [a-z0-9 ]+: "curious"\. You last noted where your attention was, [a-z0-9 ]+: "focused"\./.test(
          message.content ?? '',
        ),
    ),
  ).toBe(true);
  daemon.signal('SIGINT');
  await daemon.exit();
  expect(model.requests).toHaveLength(1);
  expect(
    [...left.keys()].filter(
      path => readFileSync(path, 'utf8') !== left.get(path),
    ),
  ).toEqual([]);
});

it("storage.schema-marker: the home and each character's data directory carry a version 15 schema.json naming its scope, the character's her id and package version too; one an older build wrote, the TypeScript daemon's 14 among them, is read as it is, and one a newer build wrote, or one malformed or no regular file, is refused and left as it was", async () => {
  const home = createHome();
  const first = await startDaemon(home, fixedReplies);

  await wireOf(first).start('mira');
  first.signal('SIGINT');
  await first.exit();

  const homeMarker = join(home, 'schema.json');
  const miraMarker = join(home, 'character-data', 'mira', 'schema.json');
  const readMarker = (path: string): unknown =>
    JSON.parse(readFileSync(path, 'utf8'));
  const markers = {home: readMarker(homeMarker), mira: readMarker(miraMarker)};

  expect(markers).toEqual({
    home: {
      schemaVersion: 15,
      scope: 'home',
      createdAt: expect.any(String) as string,
    },
    mira: {
      schemaVersion: 15,
      scope: 'character-data',
      characterId: 'mira',
      materializedCharacterPackageVersion: '2.2.0',
      createdAt: expect.any(String) as string,
    },
  });

  // What the refusal says of each damage, and the bytes put in the marker's
  // place: none for a directory.
  const damages = (marker: unknown): [string, string | undefined][] => [
    [
      'written by a newer Project02',
      JSON.stringify({...(marker as object), schemaVersion: 99}),
    ],
    ['not valid JSON', '{"schemaVersion":'],
    ['must be a regular file', undefined],
  ];
  const plant = (path: string, bytes: string | undefined): void => {
    rmSync(path, {recursive: true});

    if (bytes === undefined) {
      mkdirSync(path);
    } else {
      writeFileSync(path, bytes);
    }
  };

  for (const [path, marker] of [
    [miraMarker, markers.mira],
    [homeMarker, markers.home],
  ] as const) {
    const older = JSON.stringify({...(marker as object), schemaVersion: 14});

    plant(path, older);

    const daemon = await startDaemon(home, fixedReplies);

    expect(await wireOf(daemon).start('mira'), path).toMatchObject({
      character: {state: 'ready'},
    });
    daemon.signal('SIGINT');
    await daemon.exit();
    expect(contentsOf(path), path).toBe(older);
    plant(path, JSON.stringify(marker));
  }

  for (const [says, bytes] of damages(markers.mira)) {
    plant(miraMarker, bytes);

    const daemon = await startDaemon(home, fixedReplies);

    expect(await wireOf(daemon).start('mira'), says).toMatchObject({
      character: {
        state: 'failed',
        diagnostic: expect.stringContaining(says) as string,
      },
    });
    daemon.signal('SIGINT');
    await daemon.exit();
    expect(contentsOf(miraMarker), says).toEqual(bytes ?? []);
  }

  plant(miraMarker, JSON.stringify(markers.mira));

  for (const [says, bytes] of damages(markers.home)) {
    plant(homeMarker, bytes);

    const refused = serve(['--store', home], fixedReplies);

    expect(await refused.exit(), says).toBe(1);
    expect(refused.stderr(), says).toContain(says);
    expect(contentsOf(homeMarker), says).toEqual(bytes ?? []);
  }
});

it("storage.no-secrets-in-logs: a credential under a credential-shaped key the model provider sends back, in a call's input or beside the token counts, is redacted in the session log, which never holds its value", async () => {
  const credential = 'provider-echoed-credential';
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'mira');
  const input = (secret: string) => ({
    mood: 'curious',
    api_key: secret,
    nested: {access_token: secret, kept: 'as is'},
  });

  model.answer(
    {
      chunks: [
        ...toolCall({
          index: 0,
          id: 'call_patch',
          name: 'character_state_patch',
          arguments: JSON.stringify(input(credential)),
        }),
        finish('tool_calls'),
        {
          choices: [],
          usage: {prompt_tokens: 1, completion_tokens: 1, api_key: credential},
        },
      ],
    },
    reply('Hello.'),
  );
  await say('Hello?', 'hello');

  const records = sessionLog(home, 'mira', 'mira.1');
  const kept = input('[redacted]');

  expect(JSON.stringify(records)).not.toContain(credential);
  expect(
    records.find(record => record['kind'] === 'role_model_round'),
  ).toMatchObject({
    output: {toolCalls: [{name: 'character_state.patch', input: kept}]},
    usage: {promptTokens: 1, completionTokens: 1},
    result: {decision: {toolCalls: [{input: kept}]}},
  });
});

it("storage.temp-residue-cleanup: the temp file a writer that is gone left beside a file the store replaces whole, the home's config.json or a plugin's state, is removed by the next write there, and unrelated files are kept", async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const first = await startDaemon(home);
  const sayFirst = await converse(wireOf(first), 'mira');
  const note = (text: string): readonly [name: string, input: object] => [
    'memory_update',
    {operations: [{action: 'add', target: 'notes', text}]},
  ];

  model.answer(calling(note('Likes tea.')), reply('Noted.'));
  await sayFirst('Remember tea.', 'one');
  first.signal('SIGINT');
  await first.exit();

  const memory = join(
    home,
    'character-data',
    'mira',
    'plugin-data',
    'character-memory',
  );
  const temp = (directory: string, name: string) =>
    join(directory, `${name}.${randomUUID()}.tmp`);
  const abandoned = [temp(home, '.config.json'), temp(memory, '.memory.json')];
  const kept = [temp(home, '.unrelated'), temp(memory, 'notes')];

  for (const path of [...abandoned, ...kept]) {
    writeFileSync(path, 'residue');
  }

  const wire = wireOf(await startDaemon(home));
  const say = await converse(wire, 'mira');

  model.answer(calling(note('Likes coffee.')), reply('Noted.'));
  await say('Remember coffee.', 'two');
  await saveConfig(
    wire,
    {scope: 'global'},
    {kind: 'set', path: 'project02.userDisplayName', value: 'Sam'},
  );
  expect(abandoned.filter(path => existsSync(path))).toEqual([]);
  expect(kept.filter(path => !existsSync(path))).toEqual([]);
});

it("storage.stale-lock-reclaim: a lease a killed daemon held is the next run's at once, since the kernel let its lock go: the next run takes the session's writer lock and stamps it its own, whatever stamp the dead holder left beside it, a torn one included", async () => {
  const home = createHome();
  const killed = await startDaemon(home, fixedReplies);
  const killedWire = wireOf(killed);
  const sayKilled = await converse(killedWire, 'mira');
  const locks = join(home, 'character-data', 'mira', '.locks');
  const writer = 'session-writer:mira.1';
  const {stamp} = lockOf(locks, writer);

  await sayKilled('Hello.', 'hello');
  killed.signal('SIGKILL');
  await killed.exit();
  expect(writersOf(locks)).toEqual([writer]);
  // A stamp is written as a note, never replaced whole: a crash can cut it short.
  writeFileSync(stamp, '{"resourceKey":');

  const next = await startDaemon(home, fixedReplies);
  const say = await converse(wireOf(next), 'mira');

  expect(await say('Still there?', 'still')).toMatchObject({
    status: 'completed',
  });
  expect(JSON.parse(readFileSync(stamp, 'utf8'))).toMatchObject({
    resourceKey: writer,
    pid: next.pid,
  });
});

it('storage.sqlite-views: a SQLite view another program holds locked is reported and kept as it is, and one that is no database is rebuilt', async () => {
  const model = await startModelServer();
  const stopped = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const first = await startDaemon(stopped);

  const say = await converse(wireOf(first), 'mira');

  model.answer(reply('Tea, always.'));
  await say('Tea or coffee?', 'tea');
  first.signal('SIGINT');
  await first.exit();

  /** A copy of the stopped home, its session index the one the test puts there. */
  const withIndex = (bytes: string): {home: string; index: string} => {
    const home = createHome();
    const index = join(
      home,
      'character-data',
      'mira',
      'plugin-data',
      'session-history',
      'session-index.sqlite',
    );

    cpSync(stopped, home, {recursive: true});
    writeFileSync(index, bytes);

    return {home, index};
  };
  const searched = async (home: string): Promise<unknown> => {
    const daemon = await startDaemon(home);
    const say = await converse(wireOf(daemon), 'mira');

    model.answer(calling(['sessions_search', {query: 'tea'}]), reply('Found.'));
    expect(await say('Did we talk about tea?', 'search')).toMatchObject({
      status: 'completed',
    });
    daemon.signal('SIGINT');
    await daemon.exit();

    return toolResults(model.requests.at(-1)).at(-1);
  };
  const locked = withIndex('');
  // Another program's database in its place, which it holds locked.
  const holder = new DatabaseSync(locked.index);

  onTestFinished(() => {
    holder.close();
  });
  holder.exec(
    'CREATE TABLE keepsake (id INTEGER PRIMARY KEY); INSERT INTO keepsake (id) VALUES (7); BEGIN EXCLUSIVE',
  );
  expect(await searched(locked.home)).toMatchObject({
    status: 'rejected',
    reason: 'session_history_read_failed',
  });
  holder.exec('ROLLBACK');

  // Through the path, not the handle: the file there is still the holder's.
  const stillThere = new DatabaseSync(locked.index);

  try {
    expect(stillThere.prepare('SELECT id FROM keepsake').all()).toEqual([
      {id: 7},
    ]);
  } finally {
    stillThere.close();
  }

  const corrupt = withIndex('This is no database.');

  expect(await searched(corrupt.home)).toMatchObject({status: 'accepted'});
  expect(readFileSync(corrupt.index).subarray(0, 16).toString('latin1')).toBe(
    'SQLite format 3\0',
  );
});
