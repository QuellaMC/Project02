import {describe, expect, it} from 'vitest';

import type {
  PluginPreviewOutcome,
  WorldCharacter,
  WorldOutcome,
  WorldPassage,
  WorldPlugin,
  WorldPreview,
} from '@project02/wire/contract';
import {
  herWorldRead,
  pluginFileAdded,
  pluginFilePreviewed,
  pluginRemoveEnded,
  pluginShownOf,
  worldCharacterOf,
  worldOffered,
  worldShown,
} from './her-world.ts';
import {
  scriptFileRefusal,
  settingsOpened,
  unreadWarning,
  windowPage,
} from './settings.ts';
import {initialState, type SettingsPage, type WebState} from './store.ts';
import type {Clock} from './thread-layout.ts';

/** The moment the tests call now: Monday, December 7, 2026, at 6:00 PM in London. */
const london: Clock = {
  now: Date.parse('2026-12-07T18:00:00.000Z'),
  locale: 'en-US',
  timeZone: 'Europe/London',
};

/** Sevenlock as a file brings it, with three of its places, two plugins and two passages of its lore. */
const sevenlock: WorldPreview = {
  id: 'sevenlock',
  name: 'Sevenlock',
  places: [
    {name: 'The Post Room', icon: 'envelope', tint: 'blue'},
    {name: 'The Canal', icon: 'drop', tint: 'teal'},
    {name: 'Her Attic', icon: 'bed', tint: 'indigo'},
  ],
  plugins: [
    {name: 'Weather', icon: 'cloud', tint: 'blue'},
    {name: 'The Barge', icon: 'box', tint: 'brown'},
  ],
  pluginsMay: ['Keep their own data', 'Tell her what is happening there'],
  lore: ['The Heron', 'The Canal Charter'],
  standing: {status: 'comes_with_her'},
};

function living(
  id: string,
  displayName: string,
  place: string,
): WorldCharacter {
  return {id, displayName, place, since: '2026-12-07T17:40:00.000Z'};
}

/** A plugin of her world, its package's unless `shape` says otherwise. */
function plugin(
  id: string,
  name: string,
  shape: Partial<WorldPlugin> = {},
): WorldPlugin {
  return {
    id,
    name,
    summary: `${name}, in her world`,
    version: '1.0.0',
    icon: 'box',
    tint: 'brown',
    itMay: ['Keep its own data', 'Tell her what is happening there'],
    wakes: false,
    mayWake: true,
    added: false,
    ...shape,
  };
}

/** The Barge, which The Port comes with and which wakes her, and Market Day, which the person added. */
const plugins = [
  plugin('barge', 'The Barge', {wakes: true}),
  plugin('market', 'Market Day', {added: true}),
];

/** The Port, Mira in the bakery since 5:40 PM, Juno with her when `shared`, its two plugins, and no lore. */
function port(shared: boolean): WorldOutcome {
  return {
    status: 'ok',
    id: 'the-port',
    name: {text: 'The Port'},
    places: [
      {
        id: 'flat',
        name: {text: 'The Flat'},
        icon: 'bed',
        tint: 'indigo',
        things: [],
        comesWithWorld: true,
      },
      {
        id: 'bakery',
        name: {text: 'パン屋', translation: 'The Bakery'},
        icon: 'fork',
        tint: 'orange',
        things: [],
        comesWithWorld: true,
      },
    ],
    characters: [
      living('mira', 'Mira', 'bakery'),
      ...(shared ? [living('juno', 'Juno', 'flat')] : []),
    ],
    journal: [],
    kinds: [],
    plugins,
    lore: [],
  };
}

/** The window on `page`, her world read as `world` says when it says. */
function windowOn(page: SettingsPage, world?: WorldOutcome): WebState {
  const state = settingsOpened(initialState, page);

  return world === undefined ? state : herWorldRead(state, 'mira', world);
}

const herPage: SettingsPage = {kind: 'character', characterId: 'mira'};

describe('her world in the settings window', () => {
  it("draws the world a file brings by its name and how it stands, its places and its plugins as tiles with how many there are and what its plugins may do, the titles of its lore in its order with how many there are, and for one that is not here what the file names with the daemon's sentence", () => {
    expect(worldOffered(sevenlock)).toEqual({
      name: 'Sevenlock',
      standing: 'Comes with Her',
      places: {tiles: sevenlock.places, count: '3 Places'},
      plugins: {
        tiles: sevenlock.plugins,
        count: '2 Plugins',
        may: sevenlock.pluginsMay,
      },
      lore: {titles: 'The Heron, The Canal Charter', count: '2 Passages'},
    });
    expect(
      worldOffered({
        ...sevenlock,
        places: sevenlock.places.slice(0, 1),
        plugins: sevenlock.plugins.slice(0, 1),
        lore: sevenlock.lore.slice(0, 1),
        standing: {status: 'already_here'},
      }),
    ).toMatchObject({
      standing: 'Already Here',
      places: {count: '1 Place'},
      plugins: {count: '1 Plugin'},
      lore: {titles: 'The Heron', count: '1 Passage'},
    });
    expect(
      worldOffered({
        id: 'the-yard',
        name: 'the-yard',
        places: [],
        plugins: [],
        pluginsMay: [],
        lore: [],
        standing: {
          status: 'not_here',
          message: 'Her world "the-yard" is not here.',
        },
      }),
    ).toEqual({name: 'the-yard', note: 'Her world "the-yard" is not here.'});
  });

  it("is read by her page, Lore and a passage's page, the page of a plugin of her world and a plugin's file for it, keeps her newest read, and says where she is since when while she is there, in the words the person reads, who else lives there, and its plugins", () => {
    const pages: readonly (SettingsPage | undefined)[] = [
      herPage,
      {kind: 'lore', characterId: 'mira'},
      {kind: 'passage', characterId: 'mira', passage: 'ferry'},
      {kind: 'world-plugin', characterId: 'mira', pluginId: 'barge'},
      {
        kind: 'plugin-file',
        characterId: 'mira',
        fileName: 'market-day.js',
        preview: {status: 'failed', message: 'No.'},
      },
      {kind: 'needs', characterId: 'mira'},
      undefined,
    ];
    const read = windowOn(herPage, port(false));

    expect(pages.map(worldCharacterOf)).toEqual([
      'mira',
      'mira',
      'mira',
      'mira',
      'mira',
      undefined,
      undefined,
    ]);
    expect(read.settings?.worlds.get('mira')).toEqual(port(false));
    expect(herWorldRead(initialState, 'mira', port(false))).toBe(initialState);
    expect(worldShown(port(false), 'mira', london, 'ja')).toEqual({
      now: [
        {text: 'The Bakery', translation: {text: 'パン屋', lang: 'ja'}},
        {text: ', since 5:40 PM'},
      ],
      others: [],
      plugins,
    });
    expect(worldShown(port(true), 'mira', london).others).toEqual([
      {id: 'juno', name: 'Juno'},
    ]);
    expect(worldShown(port(true), 'nova', london)).toEqual({
      others: [
        {id: 'mira', name: 'Mira'},
        {id: 'juno', name: 'Juno'},
      ],
      plugins,
    });
    expect(
      worldShown(
        {status: 'refused', reason: 'no_world', message: 'Mira has no world.'},
        'mira',
        london,
      ),
    ).toEqual({others: []});
    expect(worldShown(undefined, 'mira', london)).toEqual({others: []});
  });

  it("draws a plugin's page with the world it is in, its version and whether it comes with the world or from a file; and the page of one her world no longer lists, removed here or anywhere, gives way to her page, as a plugin's page or file does while her world cannot be read; a passage's page whose passage her world no longer holds gives way to Lore, and to her page once her world knows nothing or cannot be read", () => {
    const bargePage = {
      kind: 'world-plugin',
      characterId: 'mira',
      pluginId: 'barge',
    } as const;
    const lorePage = {kind: 'lore', characterId: 'mira'} as const;
    const ferryPage = {
      kind: 'passage',
      characterId: 'mira',
      passage: 'ferry',
    } as const;
    const passage = (name: string): WorldPassage => ({
      name,
      title: name,
      words: [name],
      text: `The ${name} of The Port.`,
    });
    const knowing = {
      ...port(false),
      lore: [passage('ferry'), passage('ovens')],
    };
    const forgot = {...knowing, lore: knowing.lore.slice(1)};
    const marketFile = {
      kind: 'plugin-file',
      characterId: 'mira',
      fileName: 'market-day.js',
      preview: {status: 'failed', message: 'No.'},
    } as const;
    const unread = {
      status: 'failed',
      message: 'Her world could not be read.',
    } as const;
    const without = {...port(false), plugins: plugins.slice(1)};

    expect(pluginShownOf(port(false), 'barge')).toEqual({
      plugin: plugins[0],
      world: 'The Port',
      line: 'In The Port. Version 1.0.0, comes with the world.',
    });
    expect(pluginShownOf(port(false), 'market')?.line).toBe(
      'In The Port. Version 1.0.0, from a file.',
    );
    expect(pluginShownOf(without, 'barge')).toBeUndefined();
    expect(pluginShownOf(unread, 'barge')).toBeUndefined();
    expect(windowPage(windowOn(bargePage, port(false)))).toEqual(bargePage);
    expect(windowPage(windowOn(bargePage, without))).toEqual(herPage);
    expect(windowPage(windowOn(bargePage, unread))).toEqual(herPage);
    expect(windowPage(windowOn(marketFile, port(false)))).toEqual(marketFile);
    expect(windowPage(windowOn(marketFile, unread))).toEqual(herPage);
    expect(
      windowPage(herWorldRead(windowOn(bargePage), 'nova', unread)),
    ).toEqual(bargePage);
    expect(windowPage(windowOn(ferryPage, knowing))).toEqual(ferryPage);
    expect(windowPage(windowOn(ferryPage, forgot))).toEqual(lorePage);
    expect(windowPage(windowOn(ferryPage, port(false)))).toEqual(herPage);
    expect(windowPage(windowOn(ferryPage, unread))).toEqual(herPage);
  });

  it("offers a plugin from a file: the offer keeps the file's text only while it holds a plugin, says nobody read it, and a file too large to be a plugin is never sent; adding it opens its page, a refusal stays on the offer, and an offer the person left hears it as a notice; removed, its page gives way to hers, and a removal refused stays on its page, asking, or is a notice once the person left", () => {
    const text = "export const manifest = {id: 'market'};";
    const offer: PluginPreviewOutcome = {
      status: 'ok',
      id: 'market',
      name: 'Market Day',
      summary: 'A market on the quay every Saturday',
      version: '1.0.0',
      icon: 'bag',
      tint: 'orange',
      itMay: ['Keep its own data'],
    };
    const shown = pluginFilePreviewed(
      windowOn(herPage),
      'mira',
      {name: 'market-day.js', text},
      offer,
    );
    const asked = {
      kind: 'plugin-file',
      characterId: 'mira',
      fileName: 'market-day.js',
      text,
      preview: offer,
    } as const;
    const blank: PluginPreviewOutcome = {
      status: 'refused',
      reason: 'not_a_plugin',
      message: 'Manifest name must not be blank.',
    };

    expect(windowPage(shown)).toEqual(asked);
    expect(
      windowPage(
        pluginFilePreviewed(shown, 'mira', {name: 'blank.js', text}, blank),
      ),
    ).toEqual({
      kind: 'plugin-file',
      characterId: 'mira',
      fileName: 'blank.js',
      preview: blank,
    });
    expect(
      pluginFilePreviewed(initialState, 'mira', {name: 'a.js', text}, offer),
    ).toBe(initialState);
    expect(unreadWarning('plugin')).toBe(
      'Nobody at Project02 has read this plugin. Add it only if it comes from someone you trust.',
    );
    expect(scriptFileRefusal('plugin', 256 * 1024)).toBeUndefined();
    expect(scriptFileRefusal('plugin', 256 * 1024 + 1)).toBe(
      'This file is too large to be a plugin.',
    );

    const added = {status: 'ok', id: 'market'} as const;
    const bargeId = {
      status: 'refused',
      reason: 'comes_with_world',
      message: 'Her world comes with a plugin of the same id, The Barge.',
    } as const;
    const marketPage = {
      kind: 'world-plugin',
      characterId: 'mira',
      pluginId: 'market',
    } as const;

    expect(windowPage(pluginFileAdded(shown, asked, added))).toEqual(
      marketPage,
    );
    expect(windowPage(pluginFileAdded(shown, asked, bargeId))).toEqual({
      ...asked,
      problem: bargeId.message,
    });

    const left = windowOn(herPage);

    expect(pluginFileAdded(left, asked, added)).toBe(left);
    expect(pluginFileAdded(left, asked, bargeId).notices).toEqual([
      bargeId.message,
    ]);

    const asking = windowOn({...marketPage, removing: {}});
    const refusal = {
      status: 'refused',
      reason: 'unknown_plugin',
      message: 'There is no plugin "market" in her world.',
    } as const;

    expect(
      windowPage(pluginRemoveEnded(asking, 'mira', 'market', refusal)),
    ).toEqual({...marketPage, removing: {problem: refusal.message}});
    expect(pluginRemoveEnded(left, 'mira', 'market', refusal).notices).toEqual([
      refusal.message,
    ]);
    expect(
      windowPage(pluginRemoveEnded(asking, 'mira', 'market', {status: 'ok'})),
    ).toEqual(herPage);
    expect(pluginRemoveEnded(left, 'mira', 'market', {status: 'ok'})).toBe(
      left,
    );
  });
});
