import {describe, expect, it} from 'vitest';

import type {
  CharacterSummary,
  GatewayHealth,
  PortraitOutcome,
} from '@project02/wire/contract';
import {
  keepPortraits,
  noPortraits,
  picturesIn,
  type Portraits,
} from './portraits.ts';

/** Health naming each character, with her portrait's text where she has one. */
function health(
  ...characters: readonly (readonly [string, string?])[]
): GatewayHealth {
  return {
    protocolVersion: 22,
    homeRoot: '/home/person/.project02',
    userDisplayName: 'Sam',
    config: {diagnostics: []},
    packages: {diagnostics: []},
    characters: characters.map(([id, portrait]): CharacterSummary => ({
      id,
      displayName: id,
      ...(portrait === undefined ? {} : {portrait}),
      enabled: true,
      builtIn: false,
      state: 'ready',
    })),
    connectors: [],
    accounts: [],
    chatgpt: {state: 'signed_out'},
  };
}

/**
 * A surface's value and its keeper, over a stand-in client whose every
 * read waits for the test to answer it; and the picture a face of each
 * character finds in the value.
 */
function surface() {
  let state: Portraits = noPortraits;
  const asked: {
    readonly characterId: string;
    readonly answer: (outcome: PortraitOutcome) => Promise<void>;
    readonly fail: () => Promise<void>;
  }[] = [];
  const heard = keepPortraits({
    getState: () => state,
    apply: reduce => {
      state = reduce(state);
    },
    client: {
      portrait: characterId =>
        new Promise<PortraitOutcome>((resolve, reject) => {
          // Each settles the read, then lets what the keeper does with it run.
          asked.push({
            characterId,
            answer: async outcome => {
              resolve(outcome);
              await Promise.resolve();
            },
            fail: async () => {
              reject(new Error('The app could not be reached.'));
              await Promise.resolve();
            },
          });
        }),
    },
  });

  return {
    heard,
    asked,
    getState: () => state,
    pictures: (...characterIds: readonly string[]) =>
      characterIds.map(picturesIn(state)),
  };
}

function picture(data: string): PortraitOutcome {
  return {status: 'ok', mediaType: 'image/png', data};
}

describe('her portrait', () => {
  it('is asked for once health says she has one, never again while it says the same text, however often it says it; once read, her picture is what every face of hers finds; a new text asks again, an answer for a text no longer hers is let go, and so is she, once she has none or is gone', async () => {
    const {heard, asked, getState, pictures} = surface();

    heard(health(['mira', '2.2.0'], ['nova']));
    heard(health(['mira', '2.2.0'], ['nova']));
    expect(asked.map(read => read.characterId)).toEqual(['mira']);
    expect(pictures('mira')).toEqual([undefined]);

    await asked[0]?.answer(picture('iVBO'));
    expect(pictures('mira', 'nova')).toEqual([
      'data:image/png;base64,iVBO',
      undefined,
    ]);

    const read = getState();

    heard(health(['mira', '2.2.0'], ['nova']));
    expect(getState()).toBe(read);

    heard(health(['mira', '2.3.0'], ['nova', '1.0.0']));
    expect(pictures('mira')).toEqual([undefined]);
    heard(health(['mira', '2.4.0'], ['nova', '1.0.0']));
    expect(asked.map(read => read.characterId)).toEqual([
      'mira',
      'mira',
      'nova',
      'mira',
    ]);

    await asked[1]?.answer(picture('old'));
    expect(pictures('mira')).toEqual([undefined]);
    await asked[3]?.answer(picture('new'));
    await asked[2]?.answer(picture('nova'));
    expect(pictures('mira', 'nova')).toEqual([
      'data:image/png;base64,new',
      'data:image/png;base64,nova',
    ]);

    heard(health(['mira']));
    expect(getState().portraits).toEqual(new Map());
    expect(asked).toHaveLength(4);
  });

  it('that cannot be had is none, and is not asked for again while her text stays: the daemon says she has none, or knows her no more, or nothing answers', async () => {
    const {heard, asked, getState, pictures} = surface();
    const said = health(
      ['mira', '2.2.0'],
      ['nova', '1.0.0'],
      ['kana', '1.0.0'],
    );

    heard(said);
    await asked[0]?.answer({status: 'none'});
    await asked[1]?.answer({
      status: 'refused',
      reason: 'unknown_character',
      message: 'No character is named nova.',
    });
    await asked[2]?.fail();
    expect(pictures('mira', 'nova', 'kana')).toEqual([
      undefined,
      undefined,
      undefined,
    ]);

    const unread = getState();

    heard(said);
    expect(getState()).toBe(unread);
    expect(asked).toHaveLength(3);
  });
});
