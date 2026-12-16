import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {crc32, deflateRawSync} from 'node:zlib';

import {fileOf, type App} from './apps.ts';
import {onTestFinished} from './runner.ts';

/** A file's text or bytes, or a directory of more. */
type Tree = {readonly [name: string]: string | Uint8Array | Tree};

/**
 * A home of the test's own, removed after it: empty for `serve --init` to
 * create, or seeded with the files the test names. Canonical, since a
 * daemon reports its home by its real path and macOS links the temp dir.
 */
export function createHome(seed: Tree = {}): string {
  const home = realpathSync(mkdtempSync(join(tmpdir(), 'project02-home-')));

  onTestFinished(() => {
    rmSync(home, {recursive: true, force: true});
  });
  plant(home, seed);

  return home;
}

function plant(directory: string, tree: Tree): void {
  mkdirSync(directory, {recursive: true});

  for (const [name, entry] of Object.entries(tree)) {
    if (typeof entry === 'string' || entry instanceof Uint8Array) {
      writeFileSync(join(directory, name), entry);
    } else {
      plant(join(directory, name), entry);
    }
  }
}

/**
 * The files of `tree` zipped as a file manager zips a folder: each folder
 * an entry of its own before what it holds, each file deflated.
 */
export function zipOf(tree: Tree): Uint8Array {
  const entries: Buffer[] = [];
  const directory: Buffer[] = [];
  let offset = 0;

  const add = (path: string, file?: string | Uint8Array): void => {
    const name = Buffer.from(path);
    const data = file === undefined ? undefined : Buffer.from(file);
    const packed = data === undefined ? Buffer.alloc(0) : deflateRawSync(data);
    // Flags (names in UTF-8), method, time, date, CRC-32, sizes, the name's
    // length and no extra field: what a local header and the central
    // directory's both say of an entry.
    const described = fields(
      [0x0800, 2],
      [data === undefined ? 0 : 8, 2],
      [0, 2],
      [0x21, 2],
      [data === undefined ? 0 : crc32(data), 4],
      [packed.length, 4],
      [data?.length ?? 0, 4],
      [name.length, 2],
      [0, 2],
    );
    const entry = Buffer.concat([
      fields([0x04034b50, 4], [20, 2]),
      described,
      name,
      packed,
    ]);

    directory.push(
      Buffer.concat([
        fields([0x02014b50, 4], [20, 2], [20, 2]),
        described,
        fields(
          [0, 2],
          [0, 2],
          [0, 2],
          [data === undefined ? 0x10 : 0, 4],
          [offset, 4],
        ),
        name,
      ]),
    );
    entries.push(entry);
    offset += entry.length;
  };
  const walk = (folder: string, branch: Tree): void => {
    for (const [name, entry] of Object.entries(branch)) {
      if (typeof entry === 'string' || entry instanceof Uint8Array) {
        add(`${folder}${name}`, entry);
      } else {
        add(`${folder}${name}/`);
        walk(`${folder}${name}/`, entry);
      }
    }
  };

  walk('', tree);

  const central = Buffer.concat(directory);

  return Buffer.concat([
    ...entries,
    central,
    fields(
      [0x06054b50, 4],
      [0, 2],
      [0, 2],
      [directory.length, 2],
      [directory.length, 2],
      [central.length, 4],
      [offset, 4],
      [0, 2],
    ),
  ]);
}

/** A zip record's fields, each a number and its width in bytes, little-endian. */
function fields(...values: readonly (readonly [number, 2 | 4])[]): Buffer {
  const record = Buffer.alloc(
    values.reduce((length, [, width]) => length + width, 0),
  );
  let at = 0;

  for (const [value, width] of values) {
    record.writeUIntLE(value, at, width);
    at += width;
  }

  return record;
}

/**
 * The path's permissions, for a test that provokes a permission failure.
 * Permissions do not bind root, so such a test cannot run as root.
 */
export function chmod(path: string, mode: number): void {
  if (process.getuid?.() === 0) {
    throw new Error(
      'Permissions do not bind root: run the suite as another user.',
    );
  }

  chmodSync(path, mode);
}

/** A home's `config.json` holding these settings. */
export function configJson(document: object): string {
  return JSON.stringify({version: 'project02.config.v2', ...document});
}

export function modelHome(
  model: {readonly settings: object},
  tree: Tree = {},
): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
    ...tree,
  });
}

export function replyStyleHome(model: {readonly settings: object}): string {
  return modelHome(model, {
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
}

export function portHome(model: {readonly settings: object}): string {
  const quiet = {'config.json': configJson({project02: {heartbeat: 'off'}})};

  return modelHome(model, {
    characters: {
      nova: {'project02.character.json': characterJson('nova', 'Nova')},
    },
    'character-data': {mira: quiet, nova: quiet},
  });
}

export function quietHome(
  model: {readonly settings: object},
  clock?: object,
): string {
  return quietHomeWith(
    model,
    clock === undefined
      ? {}
      : {
          'plugin-data': {
            phone: {apps: {'clock.json': JSON.stringify(clock)}},
          },
        },
  );
}

export function installedHome(
  model: {readonly settings: object},
  ...installed: readonly App[]
): string {
  const listed = installed.map(({manifest}) => ({
    id: manifest.id,
    name: manifest.name,
    summary: manifest.summary,
    version: manifest.version,
    icon: manifest.icon,
    tint: manifest.tint,
    wakes: manifest.wakes,
    reaches: manifest.reaches,
    account: manifest.account,
    views: manifest.views,
    opensOn: manifest.opensOn,
    source: 'catalog',
  }));

  return quietHomeWith(
    model,
    installed.length === 0
      ? {}
      : {
          'plugin-data': {
            phone: {
              'installed.json': JSON.stringify({apps: listed}),
              apps: Object.fromEntries(
                installed.map(app => [`${app.manifest.id}.txt`, fileOf(app)]),
              ),
            },
          },
        },
  );
}

function quietHomeWith(model: {readonly settings: object}, hers: Tree): string {
  return createHome({
    'config.json': configJson({
      project02: {...model.settings, userDisplayName: 'Sam'},
    }),
    'character-data': {
      mira: {
        'config.json': configJson({project02: {heartbeat: 'off'}}),
        ...hers,
      },
    },
  });
}

export function phoneData(home: string): string {
  return join(home, 'character-data', 'mira', 'plugin-data', 'phone');
}

/**
 * A character package's descriptor for this identity, with a one-line
 * persona at version 1.0.0; the parts given replace those whole.
 */
export function characterJson(
  id: string,
  displayName: string,
  descriptor: object = {},
): string {
  return JSON.stringify({
    format: 'project02.character.v1',
    identity: {id, displayName},
    persona: {system: [`You are ${displayName}.`]},
    meta: {version: '1.0.0'},
    ...descriptor,
  });
}

/** A world package's descriptor for this world: its id, its name, the day it begins when it says one, and its places. */
export function worldJson(world: object): string {
  return JSON.stringify({format: 'project02.world.v1', ...world});
}

/**
 * A world plugin's one file, as a world's `plugins` folder holds it: its
 * manifest, of id `id` and named `name`, a cloud on blue unless `manifest`
 * says otherwise, and `script`, its functions, beside it.
 */
export function pluginJs(
  id: string,
  name: string,
  script: string,
  manifest: object = {},
): string {
  return `export const manifest = ${JSON.stringify({
    format: 'project02.world-plugin.v1',
    id,
    name,
    summary: `${name}, in her world.`,
    version: '1.0.0',
    icon: 'cloud',
    tint: 'blue',
    ...manifest,
  })};\n\n${script}\n`;
}

/**
 * A passage of a world's lore, as its `lore` folder holds it: `# ` and its
 * title, the words that bring it to mind separated by commas, and its text.
 */
export function passageMd(
  title: string,
  words: readonly string[],
  text: string,
): string {
  return `# ${title}\n${words.join(', ')}\n\n${text}\n`;
}

/** A need as her world keeps it at its ordinary pace, at `strength`. */
export function level(strength: number): {
  readonly strength: number;
  readonly ratio: number;
} {
  return {strength, ratio: 100};
}

/** Writes into the world `world` keeps in `home` that the needs of `character`, who lives there, stood a minute ago as `levels` says, by need id; her world gives any need of hers they leave out at nothing. */
export function needsStood(
  home: string,
  world: string,
  character: string,
  levels: Readonly<Record<string, object>>,
): void {
  const file = join(home, 'world-data', world, 'world.json');
  const kept = JSON.parse(readFileSync(file, 'utf8')) as {
    readonly characters: Record<string, object>;
  };

  kept.characters[character] = {
    ...kept.characters[character],
    needs: {
      on: true,
      asOf: new Date(Date.now() - 60_000).toISOString(),
      levels,
    },
  };
  writeFileSync(file, JSON.stringify(kept));
}

export function journal(home: string, world: string): unknown[] {
  return readFileSync(join(home, 'world-data', world, 'journal.jsonl'), 'utf8')
    .trimEnd()
    .split('\n')
    .map(line => JSON.parse(line) as unknown);
}

/** The records of one of a character's sessions, as her turn log holds them. */
export function sessionLog(
  home: string,
  characterId: string,
  sessionId: string,
): Record<string, unknown>[] {
  return readFileSync(
    join(
      home,
      'character-data',
      characterId,
      'turn-log',
      sessionId,
      'raw-events.jsonl',
    ),
    'utf8',
  )
    .trimEnd()
    .split('\n')
    .map(line => JSON.parse(line) as Record<string, unknown>);
}

/** Every entry under a directory, a file with its text and a directory as null, so a later look shows whether anything changed. */
export function snapshot(directory: string): Record<string, string | null> {
  return Object.fromEntries(
    readdirSync(directory, {recursive: true, withFileTypes: true}).map(
      entry => {
        const path = join(entry.parentPath, entry.name);

        return [path, entry.isDirectory() ? null : readFileSync(path, 'utf8')];
      },
    ),
  );
}

/** The records of this kind that a character's sessions logged, session by session. */
export function sessionRecords(
  home: string,
  characterId: string,
  kind: string,
): Record<string, unknown>[] {
  const turnLog = join(home, 'character-data', characterId, 'turn-log');

  return readdirSync(turnLog, {withFileTypes: true})
    .filter(entry => entry.isDirectory())
    .map(entry => entry.name)
    .sort((left, right) => left.localeCompare(right, 'en', {numeric: true}))
    .flatMap(session => sessionLog(home, characterId, session))
    .filter(record => record['kind'] === kind);
}
