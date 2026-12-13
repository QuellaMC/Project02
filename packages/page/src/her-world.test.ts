import {describe, expect, it} from 'vitest';

import type {
  WorldCharacter,
  WorldOutcome,
  WorldPreview,
} from '@project02/wire/contract';
import {
  herWorldRead,
  worldCharacterOf,
  worldOffered,
  worldShown,
} from './her-world.ts';
import {settingsOpened} from './settings.ts';
import {initialState, type SettingsPage} from './store.ts';
import type {Clock} from './thread-layout.ts';

/** The moment the tests call now: Monday, December 7, 2026, at 6:00 PM in London. */
const london: Clock = {
  now: Date.parse('2026-12-07T18:00:00.000Z'),
  locale: 'en-US',
  timeZone: 'Europe/London',
};

/** Sevenlock as a file brings it, with three of its places and two plugins. */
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
  standing: {status: 'comes_with_her'},
};

function living(
  id: string,
  displayName: string,
  place: string,
): WorldCharacter {
  return {id, displayName, place, since: '2026-12-07T17:40:00.000Z'};
}

/** The Port, Mira in the bakery since 5:40 PM, and Juno with her when `shared`. */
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
      },
      {
        id: 'bakery',
        name: {text: 'パン屋', translation: 'The Bakery'},
        icon: 'fork',
        tint: 'orange',
        things: [],
      },
    ],
    characters: [
      living('mira', 'Mira', 'bakery'),
      ...(shared ? [living('juno', 'Juno', 'flat')] : []),
    ],
    journal: [],
    kinds: [],
  };
}

describe('her world in the settings window', () => {
  it("draws the world a file brings by its name and how it stands, its places and its plugins as tiles with how many there are and what its plugins may do, and for one that is not here what the file names with the daemon's sentence", () => {
    expect(worldOffered(sevenlock)).toEqual({
      name: 'Sevenlock',
      standing: 'Comes with Her',
      places: {tiles: sevenlock.places, count: '3 Places'},
      plugins: {
        tiles: sevenlock.plugins,
        count: '2 Plugins',
        may: sevenlock.pluginsMay,
      },
    });
    expect(
      worldOffered({
        ...sevenlock,
        places: sevenlock.places.slice(0, 1),
        plugins: sevenlock.plugins.slice(0, 1),
        standing: {status: 'already_here'},
      }),
    ).toMatchObject({
      standing: 'Already Here',
      places: {count: '1 Place'},
      plugins: {count: '1 Plugin'},
    });
    expect(
      worldOffered({
        id: 'the-yard',
        name: 'the-yard',
        places: [],
        plugins: [],
        pluginsMay: [],
        standing: {
          status: 'not_here',
          message: 'Her world "the-yard" is not here.',
        },
      }),
    ).toEqual({name: 'the-yard', note: 'Her world "the-yard" is not here.'});
  });

  it('is read by her page, keeps her newest read, and says where she is since when while she is there, in the words the person reads, and who else lives there', () => {
    const pages: readonly (SettingsPage | undefined)[] = [
      {kind: 'character', characterId: 'mira'},
      {kind: 'needs', characterId: 'mira'},
      undefined,
    ];
    const page = settingsOpened(initialState, {
      kind: 'character',
      characterId: 'mira',
    });
    const read = herWorldRead(page, 'mira', port(false));

    expect(pages.map(worldCharacterOf)).toEqual(['mira', undefined, undefined]);
    expect(read.settings?.worlds.get('mira')).toEqual(port(false));
    expect(herWorldRead(initialState, 'mira', port(false))).toBe(initialState);
    expect(worldShown(port(false), 'mira', london, 'ja')).toEqual({
      now: [
        {text: 'The Bakery', translation: {text: 'パン屋', lang: 'ja'}},
        {text: ', since 5:40 PM'},
      ],
      others: [],
    });
    expect(worldShown(port(true), 'mira', london).others).toEqual([
      {id: 'juno', name: 'Juno'},
    ]);
    expect(worldShown(port(true), 'nova', london)).toEqual({
      others: [
        {id: 'mira', name: 'Mira'},
        {id: 'juno', name: 'Juno'},
      ],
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
});
