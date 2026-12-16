import {describe, expect, it} from 'vitest';

import type {
  CharacterSummary,
  ChatMessage,
  ChatSummary,
  PendingConfirmation,
} from '@project02/wire/contract';
import {rowsOf} from './chat-rows.ts';
import {
  endInViewChanged,
  initialState,
  installSnapshot,
  threadOpened,
  type WebState,
} from './store.ts';
import type {Clock} from './thread-layout.ts';

/** The moment the tests call now: Monday, December 7, 2026, at 10:40 AM in London. */
const london: Clock = {
  now: Date.parse('2026-12-07T10:40:00.000Z'),
  locale: 'en-US',
  timeZone: 'Europe/London',
};

function character(
  id: string,
  displayName: string,
  more: Partial<CharacterSummary> = {},
): CharacterSummary {
  return {
    id,
    displayName,
    enabled: true,
    builtIn: true,
    state: 'ready',
    ...more,
  };
}

const kai = character('kai', 'Kai');
const mira = character('mira', 'Mira');
const nova = character('nova', 'Nova');
const wren = character('wren', 'Wren', {language: 'ja'});

function message(
  characterId: string,
  text: string,
  sentAt: string,
  more: Partial<ChatMessage> = {},
): ChatMessage {
  const person = characterId === 'local-user';

  return {
    messageId: `dm-${characterId}:message-1`,
    role: person ? 'user' : 'character',
    speakerId: characterId,
    speakerName: person ? 'Sam' : characterId,
    text,
    sentAt,
    app: 'messages',
    ...more,
  };
}

function chat(
  characterId: string,
  unread: number,
  newest?: ChatMessage,
): ChatSummary {
  return {
    conversationId: `dm-${characterId}`,
    members: [
      {kind: 'user', id: 'local-user'},
      {kind: 'character', id: characterId},
    ],
    unread,
    notifications: true,
    ...(newest === undefined ? {} : {newest}),
  };
}

const asking: PendingConfirmation = {
  characterId: 'mira',
  id: 'c-1',
  request: {
    pluginId: 'phone',
    toolName: 'phone.install',
    summary: 'Install "reminders" 1.0.0 from the App Store.',
    preview: {},
  },
  deadlineAt: 1_000,
};

function home(
  characters: readonly CharacterSummary[],
  chats: readonly ChatSummary[],
  confirmations: readonly PendingConfirmation[] = [],
) {
  return installSnapshot(initialState, {
    protocolVersion: 21,
    health: {
      protocolVersion: 21,
      homeRoot: '/home/person/.project02',
      userDisplayName: 'Sam',
      config: {diagnostics: []},
      packages: {diagnostics: []},
      characters,
      connectors: [],
      accounts: [],
      chatgpt: {state: 'signed_out'},
    },
    confirmations,
    pairings: [],
    turns: [],
    chats,
  });
}

describe("the person's list of chats", () => {
  it("orders her chats newest first, then the characters without one in the roster's order", () => {
    const rows = rowsOf(
      home(
        [kai, mira, nova, wren],
        [
          chat('nova', 0),
          chat('wren', 0, message('wren', 'Hi.', '2026-12-06T18:00:00.000Z')),
          chat('mira', 0, message('mira', 'Hi.', '2026-12-07T09:00:00.000Z')),
        ],
      ),
      london,
    );

    expect(rows.map(row => row.character.id)).toEqual([
      'mira',
      'wren',
      'kai',
      'nova',
    ]);
  });

  it("says on line two her ask, else the state she cannot answer in, else the newest message (hers in the person's language when translated, else in hers; the person's own after You:), else her state, with the newest message's time", () => {
    const chats = [
      chat(
        'mira',
        0,
        message('mira', 'Lo siento.', '2026-12-07T09:52:00.000Z', {
          translation: 'Sorry.',
        }),
      ),
      chat('wren', 0, message('wren', 'またね。', '2026-12-06T18:00:00.000Z')),
      chat(
        'nova',
        0,
        message('local-user', 'Bonne nuit.', '2026-12-03T22:00:00.000Z', {
          written: 'Good night.',
        }),
      ),
    ];
    const lines = (characters: readonly CharacterSummary[], waiting = false) =>
      rowsOf(home(characters, chats, waiting ? [asking] : []), london).map(
        ({character, time, line}) => [character.id, time, line],
      );

    expect(lines([kai, mira, nova, wren])).toEqual([
      ['mira', '9:52 AM', {kind: 'words', text: 'Sorry.'}],
      ['wren', 'Yesterday', {kind: 'words', text: 'またね。', lang: 'ja'}],
      ['nova', 'Thursday', {kind: 'words', text: 'You: Good night.'}],
      ['kai', undefined, {kind: 'state', asking: false}],
    ]);
    expect(
      lines(
        [
          kai,
          mira,
          {...nova, enabled: false, state: 'stopped'},
          {...wren, state: 'failed'},
        ],
        true,
      ),
    ).toEqual([
      ['mira', '9:52 AM', {kind: 'state', asking: true}],
      ['wren', 'Yesterday', {kind: 'state', asking: false}],
      ['nova', 'Thursday', {kind: 'state', asking: false}],
      ['kai', undefined, {kind: 'state', asking: false}],
    ]);
  });

  it('counts what the daemon says is unread, except in the chat being read: the open chat counts while it is not being read, and a row with a count has its time fresh; a muted chat has its bell, and a dot in place of its count while something is unread', () => {
    const newest = message('wren', 'Hi.', '2026-12-07T09:00:00.000Z');
    const chats = [
      chat('mira', 3, newest),
      {...chat('nova', 1, newest), notifications: false},
      chat('wren', 2, newest),
    ];
    const reading = (characterId: string) =>
      threadOpened(home([mira, nova, wren], chats), {
        status: 'opened',
        conversationId: `dm-${characterId}`,
        characterId,
      });
    const counts = (state: WebState) =>
      rowsOf(state, london).map(
        ({character, count, fresh, muted, dot, open}) => [
          character.id,
          count,
          fresh,
          muted,
          dot,
          open,
        ],
      );

    expect(counts(reading('mira'))).toEqual([
      ['mira', 0, false, false, false, true],
      ['nova', 0, false, true, true, false],
      ['wren', 2, true, false, false, false],
    ]);
    expect(counts(endInViewChanged(reading('mira'), false))).toEqual([
      ['mira', 3, true, false, false, true],
      ['nova', 0, false, true, true, false],
      ['wren', 2, true, false, false, false],
    ]);
    expect(counts(reading('nova'))).toEqual([
      ['mira', 3, true, false, false, false],
      ['nova', 0, false, true, false, true],
      ['wren', 2, true, false, false, false],
    ]);
  });
});
