/** Imports nothing of the page, so the chat, her phone's window and the list of chats build on it alike. */
import type {
  ChatMessage,
  ChatSummary,
  GatewayEvent,
} from '@project02/wire/contract';

export type ChatList = {readonly chats: ReadonlyMap<string, ChatSummary>};

export const noChats: ChatList = {chats: new Map()};

type Holding = {readonly messages: readonly ChatMessage[]};

export function chatsListed<State extends ChatList>(
  state: State,
  chats: readonly ChatSummary[],
): State {
  return {
    ...state,
    chats: new Map(chats.map(chat => [chat.conversationId, chat])),
  };
}

export function chatChanged<State extends ChatList>(
  state: State,
  chat: ChatSummary,
): State {
  return {...state, chats: new Map(state.chats).set(chat.conversationId, chat)};
}

/** A chat with no summary yet, which nothing was written in, is not muted. */
export function notificationsOn(chat: ChatSummary | undefined): boolean {
  return chat?.notifications ?? true;
}

/** A message the page already shows — from a page, or the same frame twice — is shown once. */
function appendMessage(
  messages: readonly ChatMessage[],
  message: ChatMessage,
): readonly ChatMessage[] {
  return messages.some(shown => shown.messageId === message.messageId)
    ? messages
    : [...messages, message];
}

export function messageJoined<Holder extends Holding>(
  holder: Holder,
  message: ChatMessage,
): Holder {
  const messages = appendMessage(holder.messages, message);

  return messages === holder.messages ? holder : {...holder, messages};
}

/** The rows a read reaches, as the daemon's history gives them. */
export function readSaid<Holder extends Holding>(
  holder: Holder,
  {reader, messageId, readAt}: Extract<GatewayEvent, {kind: 'chat_read'}>,
): Holder {
  const reached = holder.messages.findIndex(
    message => message.messageId === messageId,
  );
  const takes = (message: ChatMessage, at: number): boolean =>
    at <= reached &&
    message.readAt === undefined &&
    (message.role !== reader.kind || message.speakerId !== reader.id);

  return holder.messages.some(takes)
    ? {
        ...holder,
        messages: holder.messages.map((message, at) =>
          takes(message, at) ? {...message, readAt} : message,
        ),
      }
    : holder;
}
