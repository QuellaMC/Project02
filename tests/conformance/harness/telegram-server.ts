import type {IncomingMessage, ServerResponse} from 'node:http';
import {text} from 'node:stream/consumers';

import {frameOf, type Frame} from './events.ts';
import {configJson, createHome} from './home.ts';
import {served} from './server.ts';
import {attachEvidence, observed} from './wait.ts';

export type TelegramCall = {
  readonly token: string;
  readonly method: string;
  readonly body: Readonly<Record<string, unknown>>;
  readonly at: number;
  /** Unique only within its chat, as Telegram numbers them. */
  readonly messageId: number | undefined;
};

export type TelegramUpdate = Readonly<Record<string, unknown>> & {
  readonly update_id: number;
};

export type TelegramBot = {
  readonly token: string;
  readonly id: number;
  readonly username: string;
};

export type Account = {
  readonly id: number;
  readonly first_name: string;
  readonly username?: string;
};

export type TelegramServer = {
  readonly env: {readonly PROJECT02_TEST_TELEGRAM_API: string};
  readonly push: (token: string, ...updates: readonly TelegramUpdate[]) => void;
  readonly calls: (token: string, method?: string) => readonly TelegramCall[];
  readonly called: <T>(
    token: string,
    find: (calls: readonly TelegramCall[]) => T | undefined,
  ) => Promise<T>;
  readonly shows: (
    token: string,
    chatId: number,
    words: string,
  ) => Promise<void>;
  readonly throttle: (
    token: string,
    retryAfterSeconds: number,
    method?: string,
  ) => void;
  readonly away: () => void;
  readonly back: () => void;
};

type Bot = {
  readonly id: number;
  readonly username: string;
  updates: TelegramUpdate[];
  readonly contents: Map<string, string>;
  readonly lastMessageIds: Map<string, number>;
  throttled:
    | {readonly retryAfterSeconds: number; readonly method: string | undefined}
    | undefined;
  endWaitingPoll: (() => void) | undefined;
};

const notModifiedDescription =
  'Bad Request: message is not modified: specified new message content and reply markup are exactly the same as a current content and reply markup of the message';

export async function startTelegramServer(
  known: readonly TelegramBot[] = [],
): Promise<TelegramServer> {
  const bots = new Map<string, Bot>();
  const calls = observed<TelegramCall>();
  let away = false;
  const registered = (token: string): Bot => {
    const bot = bots.get(token);

    if (bot === undefined) {
      throw new Error(`No bot is registered for ${token}.`);
    }

    return bot;
  };
  const respond = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const body = await text(request);
    const route = /^\/bot([^/]+)\/([^/]+)$/u.exec(
      new URL(request.url ?? '/', 'http://telegram').pathname,
    );

    if (request.method !== 'POST' || route === null) {
      refuse(response, 404, 'Not Found');

      return;
    }

    const token = decodeURIComponent(route[1] ?? '');
    const method = route[2] ?? '';
    const fields = objectOf(body);
    const call = {
      token,
      method,
      body: fields,
      at: performance.now(),
      messageId: undefined as number | undefined,
    };

    calls.add(call);

    if (away) {
      request.socket.destroy();

      return;
    }

    const bot = bots.get(token);

    if (bot === undefined) {
      refuse(response, 401, 'Unauthorized');

      return;
    }

    if (
      bot.throttled !== undefined &&
      (bot.throttled.method === undefined || bot.throttled.method === method)
    ) {
      const retryAfter = bot.throttled.retryAfterSeconds;

      bot.throttled = undefined;
      envelope(response, 429, {
        ok: false,
        error_code: 429,
        description: `Too Many Requests: retry after ${String(retryAfter)}`,
        parameters: {retry_after: retryAfter},
      });

      return;
    }

    switch (method) {
      case 'getMe':
        envelope(response, 200, {ok: true, result: userOf(bot)});
        break;
      case 'getUpdates':
        await answerPoll(bot, fields, response);
        break;
      case 'sendMessage': {
        const chat = String(fields['chat_id']);

        call.messageId = (bot.lastMessageIds.get(chat) ?? 0) + 1;
        bot.lastMessageIds.set(chat, call.messageId);
        answerMessage(bot, fields, call.messageId, response);
        break;
      }
      case 'editMessageText':
        answerMessage(bot, fields, fields['message_id'], response);
        break;
      case 'answerCallbackQuery':
      case 'sendChatAction':
        envelope(response, 200, {ok: true, result: true});
        break;
      default:
        refuse(response, 404, 'Not Found');
    }
  };
  const {server, port} = await served(respond);

  attachEvidence(
    () =>
      `telegram: ${String(calls.items.length)} call(s):\n${calls.items
        .map(describeCall)
        .join('\n')}`,
  );

  for (const {token, id, username} of known) {
    bots.set(token, {
      id,
      username,
      updates: [],
      contents: new Map(),
      lastMessageIds: new Map(),
      throttled: undefined,
      endWaitingPoll: undefined,
    });
  }

  return {
    env: {PROJECT02_TEST_TELEGRAM_API: `http://127.0.0.1:${String(port)}`},
    push(token, ...updates) {
      const bot = registered(token);

      bot.updates.push(...updates);
      bot.endWaitingPoll?.();
    },
    calls: (token, method) =>
      calls.items.filter(
        call =>
          call.token === token &&
          (method === undefined || call.method === method),
      ),
    called: (token, find) =>
      calls.until(`Telegram to be called on ${token}`, items =>
        find(items.filter(call => call.token === token)),
      ),
    shows: async (token, chatId, words) => {
      await calls.until(
        `${JSON.stringify(words)} in chat ${String(chatId)} on ${token}`,
        items =>
          textsIn(
            items.filter(call => call.token === token),
            chatId,
          ).includes(words)
            ? true
            : undefined,
      );
    },
    throttle(token, retryAfterSeconds, method) {
      registered(token).throttled = {retryAfterSeconds, method};
    },
    away() {
      away = true;
      server.closeAllConnections();
    },
    back() {
      away = false;
    },
  };
}

export function textsIn(
  calls: readonly TelegramCall[],
  chatId: number,
): readonly unknown[] {
  return calls
    .filter(
      call =>
        (call.method === 'sendMessage' || call.method === 'editMessageText') &&
        call.body['chat_id'] === chatId,
    )
    .map(call => call.body['text']);
}

let lastUpdateId = 0;

export function messageFrom(
  account: Account,
  messageId: number,
  words: string | undefined,
  chat: {readonly id: number; readonly type: string} = {
    id: account.id,
    type: 'private',
  },
): TelegramUpdate {
  lastUpdateId += 1;

  return {
    update_id: lastUpdateId,
    message: {
      message_id: messageId,
      date: 0,
      chat,
      from: {...account, is_bot: false},
      ...(words === undefined
        ? {sticker: {file_id: 'sticker'}}
        : {text: words}),
    },
  };
}

export function pressOn(
  account: Account,
  messageId: number,
  data: string,
): TelegramUpdate {
  lastUpdateId += 1;

  return {
    update_id: lastUpdateId,
    callback_query: {
      id: String(lastUpdateId),
      from: {...account, is_bot: false},
      message: {
        message_id: messageId,
        date: 0,
        chat: {id: account.id, type: 'private'},
      },
      chat_instance: String(account.id),
      data,
    },
  };
}

/** An offset confirms every update before it, which Telegram then forgets. */
async function answerPoll(
  bot: Bot,
  fields: Readonly<Record<string, unknown>>,
  response: ServerResponse,
): Promise<void> {
  const offset = typeof fields['offset'] === 'number' ? fields['offset'] : 0;
  const timeoutSeconds =
    typeof fields['timeout'] === 'number' ? fields['timeout'] : 0;
  const pending = (): TelegramUpdate[] =>
    bot.updates.filter(update => update.update_id >= offset);

  bot.updates = pending();

  if (bot.updates.length === 0 && timeoutSeconds > 0) {
    await waitForUpdates(bot, timeoutSeconds, response);
  }

  envelope(response, 200, {ok: true, result: pending()});
}

function waitForUpdates(
  bot: Bot,
  timeoutSeconds: number,
  response: ServerResponse,
): Promise<void> {
  return new Promise(resolve => {
    const end = (): void => {
      clearTimeout(timer);
      response.off('close', end);

      if (bot.endWaitingPoll === end) {
        bot.endWaitingPoll = undefined;
      }

      resolve();
    };
    const timer = setTimeout(end, timeoutSeconds * 1_000);

    response.once('close', end);
    bot.endWaitingPoll = end;
  });
}

function answerMessage(
  bot: Bot,
  fields: Readonly<Record<string, unknown>>,
  messageId: unknown,
  response: ServerResponse,
): void {
  const chatId = fields['chat_id'];
  const key = `${String(chatId)}:${String(messageId)}`;
  const content = JSON.stringify([fields['text'], fields['reply_markup']]);

  if (bot.contents.get(key) === content) {
    refuse(response, 400, notModifiedDescription);

    return;
  }

  bot.contents.set(key, content);
  envelope(response, 200, {
    ok: true,
    result: {
      message_id: messageId,
      from: userOf(bot),
      chat: {id: chatId, type: 'private'},
      date: Math.floor(Date.now() / 1_000),
      text: fields['text'],
    },
  });
}

function userOf(bot: Bot): Readonly<Record<string, unknown>> {
  return {
    id: bot.id,
    is_bot: true,
    first_name: bot.username,
    username: bot.username,
  };
}

function refuse(
  response: ServerResponse,
  code: number,
  description: string,
): void {
  envelope(response, code, {ok: false, error_code: code, description});
}

function envelope(response: ServerResponse, status: number, body: object) {
  if (response.socket?.destroyed === false) {
    response
      .writeHead(status, {'content-type': 'application/json'})
      .end(JSON.stringify(body));
  }
}

function objectOf(body: string): Readonly<Record<string, unknown>> {
  try {
    const parsed: unknown = JSON.parse(body);

    return typeof parsed === 'object' &&
      parsed !== null &&
      !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : {};
  } catch {
    return {};
  }
}

function describeCall({token, method, body, at}: TelegramCall): string {
  const words = body['text'];

  return [
    at.toFixed(0),
    token,
    method,
    ...(body['chat_id'] === undefined ? [] : [JSON.stringify(body['chat_id'])]),
    ...(typeof words === 'string'
      ? [JSON.stringify(words.length > 80 ? `${words.slice(0, 80)}…` : words)]
      : []),
  ].join(' ');
}

export const miraBot = {token: '987654:mira', id: 987654, username: 'mira_bot'};
export const homeBot = {token: '123456:home', id: 123456, username: 'home_bot'};
export const alice = {id: 4242, first_name: 'Alice'};
export const bob = {id: 5151, first_name: 'Bob', username: 'bob'};
export const miraAnswers = 'Telegram: @mira_bot answers for Mira.';
export const miraOn = {
  target: {scope: 'character', characterId: 'mira'},
  username: 'mira_bot',
  state: 'on',
};

export function pairedUsers(
  accounts: readonly Account[],
): Readonly<Record<string, string>> {
  return Object.fromEntries(
    accounts.map(account => [String(account.id), account.first_name]),
  );
}

export function homeSettings(
  paired: readonly Account[],
  model?: {readonly settings: object},
): string {
  return configJson({
    ...(model === undefined ? {} : {project02: model.settings}),
    connectors: {telegram: {config: {pairedUsers: pairedUsers(paired)}}},
  });
}

export function telegramHome(
  paired: readonly Account[],
  model?: {readonly settings: object},
): string {
  return createHome({
    'config.json': homeSettings(paired, model),
    'character-data': {
      mira: {
        'config.json': configJson({
          connectors: {telegram: {config: {botToken: miraBot.token}}},
        }),
      },
    },
  });
}

export function presence(
  connected: boolean,
  bots: readonly object[],
): readonly object[] {
  return [{id: 'telegram', connected, bots}];
}

export function botsChanged(
  connected: boolean,
  bots: readonly object[],
): (frame: Frame) => boolean {
  return frameOf('health_changed', {
    health: {connectors: presence(connected, bots)},
  });
}
