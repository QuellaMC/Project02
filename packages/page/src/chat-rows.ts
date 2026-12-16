/** Worked out apart from the list, the viewer's clock passed in, so the rules are tested in Node. */
import type {
  CharacterSummary,
  ChatMessage,
  ChatSummary,
} from '@project02/wire/contract';
import {notificationsOn} from './chats.ts';
import {askersOf} from './dock.ts';
import {chatBeingRead} from './reads.ts';
import type {WebState} from './store.ts';
import {formIn, momentsOf, type Clock, type Form} from './thread-layout.ts';

export type RowLine =
  | {readonly kind: 'state'; readonly asking: boolean}
  | ({readonly kind: 'words'} & Form);

export type ChatRow = {
  readonly character: CharacterSummary;
  readonly time?: string;
  readonly fresh: boolean;
  readonly line: RowLine;
  readonly count: number;
  readonly muted: boolean;
  readonly dot: boolean;
  readonly open: boolean;
};

export function rowsOf(state: WebState, clock: Clock): readonly ChatRow[] {
  const said = momentsOf(clock);
  const askers = askersOf(state);
  const read = chatBeingRead(state)?.characterId;
  const chats = (state.health?.characters ?? []).map(character => ({
    character,
    chat: chatOf(state.chats, character.id),
  }));
  const sentAt = ({chat}: (typeof chats)[number]): number =>
    chat?.newest === undefined ? 0 : Date.parse(chat.newest.sentAt);

  return chats
    .toSorted((one, other) => sentAt(other) - sentAt(one))
    .map(({character, chat}) => {
      const unread = character.id === read ? 0 : (chat?.unread ?? 0);
      const muted = !notificationsOn(chat);
      const count = muted ? 0 : unread;

      return {
        character,
        ...(chat?.newest === undefined ? {} : {time: said(chat.newest.sentAt)}),
        fresh: count > 0,
        line: lineOf(character, chat?.newest, askers.has(character.id)),
        count,
        muted,
        dot: muted && unread > 0,
        open: state.thread?.characterId === character.id,
      };
    });
}

function chatOf(
  chats: ReadonlyMap<string, ChatSummary>,
  characterId: string,
): ChatSummary | undefined {
  return [...chats.values()].find(chat =>
    chat.members.some(
      member => member.kind === 'character' && member.id === characterId,
    ),
  );
}

function lineOf(
  character: CharacterSummary,
  newest: ChatMessage | undefined,
  asking: boolean,
): RowLine {
  if (
    asking ||
    newest === undefined ||
    (character.state !== 'ready' && character.state !== 'starting')
  ) {
    return {kind: 'state', asking};
  }

  if (newest.role === 'user') {
    return {kind: 'words', text: `You: ${newest.written ?? newest.text}`};
  }

  return {
    kind: 'words',
    ...(newest.translation === undefined
      ? formIn(newest.text, character.language)
      : {text: newest.translation}),
  };
}
