import {expect, it} from 'vitest';

import {connector, startDaemon} from './harness/daemon.ts';
import {dataOf, frameOf, openEvents, type Events} from './harness/events.ts';
import {characterJson, configJson, createHome} from './harness/home.ts';
import {
  calling,
  finish,
  reply,
  startModelServer,
  toolsOf,
  visibleReply,
} from './harness/model-server.ts';
import {
  alice,
  bob,
  botsChanged,
  homeSettings,
  messageFrom,
  miraAnswers,
  miraBot,
  miraOn,
  pairedUsers,
  startTelegramServer,
  telegramHome,
  textsIn,
  type Account,
  type TelegramServer,
} from './harness/telegram-server.ts';
import {conversationOf, converse, saveConfig, wireOf} from './harness/wire.ts';

const kanaBot = {token: '135791:kana', id: 135791, username: 'kana_bot'};

/** `send_message` as she is offered it while she has one app, byte for byte as she always was. */
const sendMessage = {
  type: 'function',
  function: {
    name: 'send_message',
    description: 'Send a message to the one you write with.',
    parameters: {
      type: 'object',
      properties: {
        text: {
          type: 'string',
          description: 'The message, exactly as you write it.',
        },
      },
      required: ['text'],
      additionalProperties: false,
    },
    strict: true,
  },
};

/** The home's allowlist, saved as its settings screen saves it. */
function pairing(...accounts: readonly Account[]): object {
  return {
    kind: 'section_field_set',
    namespace: 'connectors',
    id: 'telegram',
    field: 'pairedUsers',
    value: pairedUsers(accounts),
  };
}

/** The app the stream says her message `text` went in, and whether it asks the desktop to announce it. */
async function sentIn(
  events: Events,
  text: string,
): Promise<{app: unknown; notify: unknown}> {
  const frame = await events.next(
    frameOf('chat_message', {message: {role: 'character', text}}),
  );
  const {message, notify} = dataOf(frame) as {
    message: {app: unknown};
    notify: unknown;
  };

  return {app: message.app, notify};
}

/** Settles once the bot has told the account a pairing code. */
async function toldACode(
  telegram: TelegramServer,
  account: Account,
): Promise<void> {
  await telegram.called(miraBot.token, calls =>
    textsIn(calls, account.id).some(
      text =>
        typeof text === 'string' &&
        text.startsWith('This bot is private. Your pairing code is '),
    )
      ? true
      : undefined,
  );
}

it('connectors.telegram-app-offered: with her bot on, send_message offers the app to send in, Messages and Telegram each by its name and its id; with no bot of hers, it is offered exactly as before', async () => {
  const model = await startModelServer();
  const home = telegramHome([alice], model);
  const daemon = await startDaemon(home);
  const events = await openEvents(daemon);
  const say = await converse(wireOf(daemon), 'mira');

  model.answer(reply('Hello.'), reply('Hello again.'));
  await say('Before her bot.', 'before');

  const telegram = await startTelegramServer([miraBot]);

  connector(['--store', home], telegram.env);
  await events.next(botsChanged(true, [miraOn]));
  await say('With her bot.', 'with');

  const {parameters} = sendMessage.function;

  expect(model.requests[0]?.text).toContain(JSON.stringify(sendMessage));
  expect(toolsOf(model.requests[1])[0]).toEqual({
    ...sendMessage,
    function: {
      ...sendMessage.function,
      parameters: {
        ...parameters,
        properties: {
          ...parameters.properties,
          app: {
            type: 'string',
            enum: ['messages', 'telegram'],
            description:
              'The app to send it in: Messages ("messages") or Telegram ("telegram"). Left out, it goes in the app the last message to you came in.',
          },
        },
      },
    },
  });
});

it('connectors.telegram-page-line: a line from the page that she answers naming no app is answered in Messages: Telegram is sent nothing of it, and the stream and the scrollback say Messages', async () => {
  const model = await startModelServer();
  const home = telegramHome([alice], model);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const telegram = await startTelegramServer([miraBot]);

  connector(['--store', home], telegram.env);
  await events.next(botsChanged(true, [miraOn]));

  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');

  model.answer(reply('Hello, page.'), reply('Hello, Alice.'));
  await say('From the page.', 'page');

  // A line from Telegram after it: once its answer is in, anything of the
  // page's line would be in before it.
  const pushed = performance.now();

  telegram.push(miraBot.token, messageFrom(alice, 1, 'From Telegram.'));
  await telegram.shows(miraBot.token, alice.id, 'Hello, Alice.');
  expect(
    telegram
      .calls(miraBot.token)
      .filter(call => call.body['chat_id'] !== undefined && call.at < pushed),
  ).toEqual([]);
  expect(textsIn(telegram.calls(miraBot.token), alice.id)).toEqual([
    'Hello, Alice.',
  ]);
  expect(await sentIn(events, 'Hello, page.')).toEqual({
    app: 'messages',
    notify: true,
  });
  await expect(wire.history(conversationId)).resolves.toMatchObject({
    messages: [
      {role: 'user', text: 'From the page.', app: 'messages'},
      {role: 'character', text: 'Hello, page.', app: 'messages'},
      {role: 'user', text: 'From Telegram.', app: 'telegram'},
      {role: 'character', text: 'Hello, Alice.', app: 'telegram'},
    ],
  });
});

it('connectors.telegram-line: a line from Telegram that she answers naming no app is answered there: its chat shows her typing, kept up while she writes, then gets her message whole, once; the stream and the scrollback say Telegram, and the desktop is not asked to announce it', async () => {
  const model = await startModelServer();
  const home = telegramHome([alice], model);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const telegram = await startTelegramServer([miraBot]);

  connector(['--store', home], telegram.env);
  await events.next(botsChanged(true, [miraOn]));

  const held = model.hold();

  telegram.push(miraBot.token, messageFrom(alice, 1, 'Are you there?'));
  await held.arrived();
  // Telegram lets a typing mark go after about five seconds: while she
  // writes, the chat is shown it again.
  await telegram.called(miraBot.token, calls =>
    calls.filter(
      call =>
        call.method === 'sendChatAction' && call.body['chat_id'] === alice.id,
    ).length >= 2
      ? true
      : undefined,
  );
  // Her message streamed in two pieces, which the chat never sees apart.
  held.release({
    chunks: [...visibleReply('Here, Alice.', 13), finish('tool_calls')],
  });
  await telegram.shows(miraBot.token, alice.id, 'Here, Alice.');

  const inChat = telegram
    .calls(miraBot.token)
    .filter(call => call.body['chat_id'] === alice.id);

  expect(inChat[0]?.method).toBe('sendChatAction');
  expect(
    inChat
      .filter(call => call.method !== 'sendChatAction')
      .map(call => [call.method, call.body['text']]),
  ).toEqual([['sendMessage', 'Here, Alice.']]);
  expect(await sentIn(events, 'Here, Alice.')).toEqual({
    app: 'telegram',
    notify: false,
  });

  const {conversationId} = await conversationOf(wire, 'mira');

  await expect(wire.history(conversationId)).resolves.toMatchObject({
    messages: [
      {role: 'user', text: 'Are you there?', app: 'telegram'},
      {role: 'character', text: 'Here, Alice.', app: 'telegram'},
    ],
  });
});

it('connectors.telegram-translated: a message of hers that has a translation is posted in Telegram once: her words, an empty line, then the translation', async () => {
  const model = await startModelServer();
  // Kana's package says she speaks Japanese, so she and the person read
  // each other through the translator.
  const home = createHome({
    'config.json': homeSettings([alice], model),
    characters: {
      kana: {
        'project02.character.json': characterJson('kana', 'Kana', {
          identity: {id: 'kana', displayName: 'Kana', language: 'ja'},
        }),
      },
    },
    'character-data': {
      kana: {
        'config.json': configJson({
          connectors: {telegram: {config: {botToken: kanaBot.token}}},
        }),
      },
    },
  });

  await startDaemon(home);

  const telegram = await startTelegramServer([kanaBot]);
  const run = connector(['--store', home], telegram.env);
  const posted = 'いただきます。\n\nI would love some.';

  await run.printed('Telegram: @kana_bot answers for Kana.');
  model.answer(
    reply('お茶はいかが？'),
    reply('いただきます。'),
    reply('I would love some.'),
  );
  telegram.push(kanaBot.token, messageFrom(alice, 1, 'Some tea?'));
  await telegram.shows(kanaBot.token, alice.id, posted);
  expect(textsIn(telegram.calls(kanaBot.token), alice.id)).toEqual([posted]);
});

it('connectors.telegram-app-named: a message she sends naming Telegram goes to every paired chat though it answers a line from the page, and one naming Messages goes to none though it answers a line from Telegram; each is kept in the app named', async () => {
  const model = await startModelServer();
  const home = telegramHome([alice, bob], model);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const telegram = await startTelegramServer([miraBot]);

  connector(['--store', home], telegram.env);
  await events.next(botsChanged(true, [miraOn]));

  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');

  model.answer(
    calling(['send_message', {text: 'Hello, both of you.', app: 'telegram'}]),
    calling(['send_message', {text: 'Only in the app.', app: 'messages'}]),
    reply('Yes.'),
  );
  await say('Tell them both.', 'page');

  for (const account of [alice, bob]) {
    await telegram.shows(miraBot.token, account.id, 'Hello, both of you.');
  }

  // A line answered in Telegram after the one answered in Messages: once
  // its answer is in, the other would be in before it.
  telegram.push(
    miraBot.token,
    messageFrom(alice, 1, 'Just here?'),
    messageFrom(alice, 2, 'Still there?'),
  );
  await telegram.shows(miraBot.token, alice.id, 'Yes.');

  for (const account of [alice, bob]) {
    await telegram.shows(miraBot.token, account.id, 'Yes.');
    expect(textsIn(telegram.calls(miraBot.token), account.id)).toEqual([
      'Hello, both of you.',
      'Yes.',
    ]);
  }

  // Both lines from Telegram are in her chat before her answer to the first.
  await expect(wire.history(conversationId)).resolves.toMatchObject({
    messages: [
      {role: 'user', text: 'Tell them both.', app: 'messages'},
      {role: 'character', text: 'Hello, both of you.', app: 'telegram'},
      {role: 'user', text: 'Just here?', app: 'telegram'},
      {role: 'user', text: 'Still there?', app: 'telegram'},
      {role: 'character', text: 'Only in the app.', app: 'messages'},
      {role: 'character', text: 'Yes.', app: 'telegram'},
    ],
  });
});

it('connectors.telegram-unpaired-mid-reply: a chat unpaired while her reply is written does not get it, and a line from it after is told a pairing code instead of being carried', async () => {
  const model = await startModelServer();
  const home = telegramHome([alice, bob], model);
  const wire = wireOf(await startDaemon(home));
  const telegram = await startTelegramServer([miraBot]);
  const run = connector(['--store', home], telegram.env);

  await run.printed(miraAnswers);

  const held = model.hold();

  telegram.push(miraBot.token, messageFrom(alice, 1, 'Tell me a story.'));
  await held.arrived();
  await saveConfig(wire, {scope: 'global'}, pairing(alice));
  held.release(reply('Once upon a time.'));
  await telegram.shows(miraBot.token, alice.id, 'Once upon a time.');
  // A later reply to Alice: whatever Bob was to get of the first is in.
  model.answer(reply('The end.'));
  telegram.push(miraBot.token, messageFrom(alice, 2, 'And then?'));
  await telegram.shows(miraBot.token, alice.id, 'The end.');
  expect(textsIn(telegram.calls(miraBot.token), bob.id)).toEqual([]);

  telegram.push(miraBot.token, messageFrom(bob, 1, 'Still there?'));
  await toldACode(telegram, bob);
});
