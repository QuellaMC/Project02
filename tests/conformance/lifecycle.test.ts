import {readdirSync, readFileSync, statSync, writeFileSync} from 'node:fs';
import {type AddressInfo, createServer} from 'node:net';
import {join} from 'node:path';

import {expect, it, onTestFinished} from 'vitest';

import {
  connector,
  inspect,
  serve,
  startDaemon,
  terminal,
} from './harness/daemon.ts';
import {
  frameOf,
  openEvents,
  type Events,
  type Frame,
} from './harness/events.ts';
import {characterJson, configJson, createHome} from './harness/home.ts';
import {exchange, jsonFrom} from './harness/http.ts';
import {reply, startModelServer} from './harness/model-server.ts';
import {within} from './harness/wait.ts';
import {conversationOf, converse, saveConfig, wireOf} from './harness/wire.ts';

const fixedReplies = {PROJECT02_TEST_PROVIDER: 'deterministic'};

function record(home: string): unknown {
  return JSON.parse(readFileSync(join(home, 'daemon.json'), 'utf8'));
}

/** A character package as a home's `characters/<id>` directory holds it, its descriptor holding the parts of `descriptor` too. */
function characterPackage(
  id: string,
  displayName: string,
  descriptor: object = {},
) {
  return {
    'project02.character.json': characterJson(id, displayName, descriptor),
  };
}

/** The character's state in a ready frame's snapshot. */
function snapshotState(ready: Frame, characterId: string): string | undefined {
  const {health} = JSON.parse(ready.data ?? '') as {
    health: {characters: {id: string; state: string}[]};
  };

  return health.characters.find(character => character.id === characterId)
    ?.state;
}

/** The character's states as the stream told them: its ready snapshot, then each change. */
function statesOf(events: Events, characterId: string): string[] {
  return events.frames.flatMap(frame => {
    if (frame.event === 'ready') {
      const state = snapshotState(frame, characterId);

      return state === undefined ? [] : [state];
    }

    if (frame.event !== 'state_changed') {
      return [];
    }

    const change = JSON.parse(frame.data ?? '') as {
      characterId: string;
      state: string;
    };

    return change.characterId === characterId ? [change.state] : [];
  });
}

/** A port another program listens on until the test ends. */
async function occupiedPort(): Promise<number> {
  const server = createServer();

  onTestFinished(
    () =>
      new Promise<void>(resolve => {
        server.close(() => {
          resolve();
        });
      }),
  );
  await new Promise<void>((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });

  return (server.address() as AddressInfo).port;
}

it('lifecycle.address-line: serve prints its address as its first stdout line once it answers there', async () => {
  const home = createHome();
  const daemon = await startDaemon(home);

  expect(daemon.stdout().split('\n')[0]).toMatch(
    /^PROJECT02_GATEWAY=http:\/\/127\.0\.0\.1:\d+\/#token=[!-~]+$/u,
  );
  await expect(wireOf(daemon).health()).resolves.toMatchObject({
    homeRoot: home,
  });
});

it('lifecycle.help: serve, inspect and telegram each print their usage with --help and exit 0, with nothing on stderr', async () => {
  for (const [run, usage] of [
    [serve(['--help']), 'Usage: project02 serve '],
    [inspect(['--help']), 'Usage: project02 inspect '],
    [connector(['--help']), 'Usage: project02 telegram '],
  ] as const) {
    expect(await run.exit()).toBe(0);
    expect(run.stdout().startsWith(usage), run.stdout()).toBe(true);
    expect(run.stderr()).toBe('');
  }
});

it('lifecycle.daemon-record: while serving, daemon.json at mode 0600 holds the protocol version, token, port and running process, and a clean stop drops only the running process', async () => {
  const home = createHome();
  const daemon = await startDaemon(home);
  const address = {
    protocolVersion: 23,
    token: daemon.token,
    port: Number(new URL(daemon.origin).port),
  };

  expect(statSync(join(home, 'daemon.json')).mode & 0o777).toBe(0o600);
  expect(record(home)).toEqual({
    ...address,
    running: {pid: daemon.pid, startedAt: expect.any(String) as string},
  });
  daemon.signal('SIGINT');
  await daemon.exit();
  expect(record(home)).toEqual(address);
});

it("lifecycle.port-default-and-fallback: when another program holds the home's port, serve says so before its address line, binds a free port and records it for the next run", async () => {
  const port = await occupiedPort();
  const home = createHome({
    'daemon.json': JSON.stringify({protocolVersion: 23, token: 'kept', port}),
  });
  const moved = await startDaemon(home);

  expect(moved.stdout().split('\n').slice(0, 2)).toEqual([
    `Port ${String(port)} was taken by another program; the address has changed. Open tabs and bookmarks need the new one.`,
    `PROJECT02_GATEWAY=${moved.url}`,
  ]);
  expect(new URL(moved.origin).port).not.toBe(String(port));
  expect(record(home)).toMatchObject({
    port: Number(new URL(moved.origin).port),
  });
  moved.signal('SIGINT');
  await moved.exit();
  const again = await startDaemon(home);

  expect(again.url).toBe(moved.url);
  await expect(wireOf(again).health()).resolves.toMatchObject({
    homeRoot: home,
  });
});

it('lifecycle.stop-signals: SIGINT, SIGTERM and SIGHUP each stop it cleanly, with exit 0, nothing on stderr and no running process in the record', async () => {
  const home = createHome();

  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP'] as const) {
    const daemon = await startDaemon(home, fixedReplies);

    daemon.signal(signal);
    expect(await daemon.exit(), signal).toBe(0);
    expect(daemon.stderr(), signal).toBe('');
    expect(record(home), signal).not.toHaveProperty('running');
  }
});

it('lifecycle.stop-drains-in-flight: a stop says so, answers a line sent meanwhile 503 unavailable, finishes the turn in flight and tells it on the stream, then ends the stream and exits 0', async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({'config.json': configJson({project02: model.settings})}),
  );
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');
  const events = await openEvents(daemon);
  const held = model.hold();
  const turn = say('Still there?', 'in-flight');
  const ended = events.ended();

  await held.arrived();
  daemon.signal('SIGINT');
  await daemon.printed('Stopping; finishing what is in flight.');

  const late = await exchange(daemon, {
    method: 'POST',
    path: '/api/turns',
    headers: jsonFrom(daemon),
    body: JSON.stringify({
      conversationId,
      text: 'Too late.',
      source: 'web',
      clientMessageId: 'late',
    }),
  });

  expect(late.status).toBe(503);
  expect(JSON.parse(await late.whole())).toEqual({
    error: {code: 'unavailable', message: 'The daemon is stopping.'},
  });
  held.release(reply('Still here.'));
  expect(await turn).toMatchObject({
    status: 'completed',
    messages: [{text: 'Still there?'}, {text: 'Still here.'}],
  });
  await events.next(frameOf('chat_message', {message: {text: 'Still here.'}}));
  await events.next(
    frameOf('turn_completed', {
      clientMessageId: 'in-flight',
      status: 'completed',
    }),
  );
  await ended;
  expect(await daemon.exit()).toBe(0);
});

it('lifecycle.second-serve-hands-back: a second serve on a running home hands back its address and exits 0, leaving it serving; once it stops, a third serves on the same address', async () => {
  const home = createHome();
  const first = await startDaemon(home);
  const second = serve(['--store', home]);

  expect(await second.exit()).toBe(0);
  expect(second.stdout()).toBe(
    `Already running on this home (pid ${String(first.pid)}).\nPROJECT02_GATEWAY=${first.url}\n`,
  );
  expect(second.stderr()).toBe('');
  await expect(wireOf(first).health()).resolves.toMatchObject({
    homeRoot: home,
  });
  first.signal('SIGINT');
  await first.exit();
  const again = await startDaemon(home);

  expect(again.url).toBe(first.url);
  await expect(wireOf(again).health()).resolves.toMatchObject({
    homeRoot: home,
  });
});

it('lifecycle.second-serve-waits-takeover: a serve started while the holder stops says it waits for it, then takes the home over on the same address once the holder lets go', async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const holder = await startDaemon(home);
  const say = await converse(wireOf(holder), 'mira');
  const held = model.hold();
  const turn = say('Still there?', 'in-flight');

  await held.arrived();
  holder.signal('SIGINT');
  await holder.printed('Stopping; finishing what is in flight.');

  const next = serve(['--store', home]);

  await next.printedOnStderr(
    'Another daemon holds this home but is stopping; waiting for it.',
  );
  held.release(reply('Still here.'));
  await turn;
  expect((await next.address()).url).toBe(holder.url);
});

it('lifecycle.crash-lease-reclaimed: after SIGKILL the record still names the dead run, and the next serve takes the home on the same address', async () => {
  const home = createHome();
  const first = await startDaemon(home);

  first.signal('SIGKILL');
  await first.exit();
  expect(record(home)).toMatchObject({running: {pid: first.pid}});

  const next = await startDaemon(home);

  expect(next.url).toBe(first.url);
  await expect(wireOf(next).health()).resolves.toMatchObject({
    homeRoot: home,
  });
});

it('lifecycle.roster-boot: at boot every enabled character starts, and a disabled one is not started: health shows it switched off and not_started, and names the language of a character whose package names one, and none for the others', async () => {
  const daemon = await startDaemon(
    createHome({
      characters: {
        nova: characterPackage('nova', 'Nova'),
        zeta: characterPackage('zeta', 'Zeta', {
          identity: {id: 'zeta', displayName: 'Zeta', language: 'ja'},
        }),
      },
      'character-data': {
        mira: {'config.json': configJson({project02: {enabled: false}})},
      },
    }),
    fixedReplies,
  );
  const events = await openEvents(daemon);

  // One deadline for both: a character that keeps changing state must
  // not keep the wait alive.
  await within(
    'nova and zeta to be ready',
    (async () => {
      while (
        !['nova', 'zeta'].every(id => statesOf(events, id).includes('ready'))
      ) {
        await events.next(() => true);
      }
    })(),
  );

  const {characters} = (await wireOf(daemon).health()) as {
    readonly characters: readonly Record<string, unknown>[];
  };

  expect(characters).toMatchObject([
    {id: 'mira', enabled: false, state: 'not_started'},
    {id: 'nova', enabled: true, state: 'ready'},
    {id: 'wren', enabled: false, state: 'not_started'},
    {id: 'zeta', enabled: true, state: 'ready'},
  ]);
  expect(characters.map(character => character['language'])).toEqual([
    undefined,
    undefined,
    undefined,
    'ja',
  ]);
});

it('lifecycle.no-model: with no AI service chosen she needs a model, saying what to choose as her view does, and a line sent to her waits until choosing a service starts her and she answers it; a service taken away while she runs leaves her needing one at once, and a line sent to her then waits unread in her chat with nothing trying her again by itself, until a service is chosen again and she answers it', async () => {
  const model = await startModelServer();
  const {roleModelProvider, ...endpoint} = model.settings;
  const daemon = await startDaemon(
    createHome({'config.json': configJson({project02: endpoint})}),
    {PROJECT02_TEST_DURATIONS: 'ping=500'},
  );
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const needed = 'Choose an AI service.';
  const service = (operation: object) =>
    saveConfig(wire, {scope: 'global'}, operation);
  const choose = () =>
    service({
      kind: 'set',
      path: 'project02.roleModelProvider',
      value: roleModelProvider,
    });
  const answered = (clientMessageId: string) =>
    events.next(
      frameOf('turn_completed', {clientMessageId, status: 'completed'}),
    );
  const statesOfMira = () =>
    events.frames.filter(frameOf('state_changed', {characterId: 'mira'}));

  await wire.start('mira');
  expect(await wire.health()).toMatchObject({
    characters: [
      {id: 'mira', state: 'needs_model', diagnostic: needed},
      {id: 'wren'},
    ],
  });
  expect(await wire.configView({scope: 'global'})).toMatchObject({
    model: {ready: false, message: needed},
  });

  const {conversationId} = await conversationOf(wire, 'mira');
  const line = (text: string, clientMessageId: string) =>
    wire.turn({conversationId, text, source: 'web', clientMessageId});

  expect(await line('Hello?', 'waiting')).toMatchObject({status: 'posted'});
  model.answer(reply('Here now.'));
  await choose();
  await answered('waiting');
  await service({kind: 'unset', path: 'project02.roleModelProvider'});
  await events.next(
    frameOf('state_changed', {
      characterId: 'mira',
      state: 'needs_model',
      diagnostic: needed,
    }),
  );
  expect(await line('Still there?', 'stranded')).toMatchObject({
    status: 'posted',
  });

  // Tried again by nothing: two pings on, nothing more has happened to her.
  const needingSoFar = statesOfMira().length;

  for (let ping = 0; ping < 2; ping += 1) {
    await events.next(frame => frame.comment === 'ping');
  }

  expect(statesOfMira()).toHaveLength(needingSoFar);
  model.answer(reply('Back.'));
  await choose();
  await answered('stranded');
});

it('lifecycle.start-retry-after-fix: a character whose config is invalid fails naming the field, and once the file is fixed a start reads it again and the character is ready', async () => {
  const home = createHome({
    'config.json': configJson({project02: {contextWindowTokens: -5}}),
  });
  const wire = wireOf(await startDaemon(home, fixedReplies));

  expect(await wire.start('mira')).toMatchObject({
    character: {
      state: 'failed',
      diagnostic: expect.stringContaining('contextWindowTokens') as string,
    },
  });
  writeFileSync(join(home, 'config.json'), configJson({}));
  expect(await wire.start('mira')).toMatchObject({
    character: {state: 'ready'},
  });
});

it('lifecycle.second-signal-exits: a second stop signal during a stop ends the process at once', async () => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({'config.json': configJson({project02: model.settings})}),
  );
  const say = await converse(wireOf(daemon), 'mira');
  const held = model.hold();
  // Never released: a stop that waited for this turn would never end. Its
  // outcome is taken as it comes: the connection dies before the test looks.
  const turn = say('Still there?', 'held').then(
    () => 'answered',
    () => 'cut off',
  );

  await held.arrived();
  daemon.signal('SIGINT');
  await daemon.printed('Stopping; finishing what is in flight.');

  const second = performance.now();

  daemon.signal('SIGTERM');
  await daemon.exit();
  // At once: the turn the stop waited on is never finished.
  expect(performance.now() - second).toBeLessThan(3_000);
  expect(await turn).toBe('cut off');
});

it("lifecycle.store-consent-prompt: serve makes a store only with consent, in a folder that is empty or holds only what another program leaves there, such as Finder's metadata, which stays as it was: on a terminal a yes makes it and serves and a no exits 1, and with no terminal to ask it exits 1 naming the directory and --init, writing nothing unless told yes", async () => {
  const question = (home: string) =>
    `No Project02 store at "${home}". Create one there? [y/N]`;
  const accepted = createHome({'.DS_Store': 'Finder'});
  const yes = terminal(['--store', accepted]);

  // Asked before anything is made.
  await yes.shows(question(accepted));
  expect(readdirSync(accepted)).toEqual(['.DS_Store']);
  yes.type('y\n');
  await expect(wireOf(await yes.address()).health()).resolves.toMatchObject({
    homeRoot: accepted,
  });
  expect(readFileSync(join(accepted, '.DS_Store'), 'utf8')).toBe('Finder');

  const declined = createHome();
  const no = terminal(['--store', declined]);

  await no.shows(question(declined));
  no.type('n\n');
  expect(await no.exit()).toBe(1);
  expect(readdirSync(declined)).toEqual([]);

  const unasked = createHome();
  const run = serve(['--store', unasked]);

  expect(await run.exit()).toBe(1);
  expect(run.stderr()).toContain(`No Project02 store at "${unasked}"`);
  expect(run.stderr()).toContain('--init');
  expect(readdirSync(unasked)).toEqual([]);
});
