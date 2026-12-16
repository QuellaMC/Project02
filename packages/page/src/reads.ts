/** Her phone's window never counts: it is her phone, and its session asks nothing of this. */
import type {Thread, WebState} from './store.ts';

/** A message of hers the person read: its conversation, and its id. */
export type Read = {
  readonly conversationId: string;
  readonly messageId: string;
};

export function chatBeingRead(state: WebState): Thread | undefined {
  return state.focused &&
    state.endInView &&
    state.settings === undefined &&
    state.connection.status === 'live'
    ? state.thread
    : undefined;
}

export function readOf(
  told: ReadonlyMap<string, string>,
  state: WebState,
):
  | {readonly read: Read; readonly told: ReadonlyMap<string, string>}
  | undefined {
  const thread = chatBeingRead(state);

  if (thread === undefined) {
    return undefined;
  }

  const {conversationId} = thread;
  const hers = [...(thread.stale ?? []), ...thread.messages].findLast(
    message => message.role === 'character',
  );

  if (hers === undefined || told.get(conversationId) === hers.messageId) {
    return undefined;
  }

  return {
    read: {conversationId, messageId: hers.messageId},
    told: new Map(told).set(conversationId, hers.messageId),
  };
}
