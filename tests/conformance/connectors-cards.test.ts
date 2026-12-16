import {readFileSync} from 'node:fs';
import {join} from 'node:path';

import {expect, it} from 'vitest';

import {connector, startDaemon} from './harness/daemon.ts';
import {dataOf, frameOf, openEvents, type Events} from './harness/events.ts';
import {configJson, createHome} from './harness/home.ts';
import {asksForTone, reply, startModelServer} from './harness/model-server.ts';
import {
  alice,
  bob,
  homeBot,
  messageFrom,
  miraAnswers,
  miraBot,
  pairedUsers,
  pressOn,
  startTelegramServer,
  type Account,
  type TelegramBot,
  type TelegramCall,
  type TelegramServer,
} from './harness/telegram-server.ts';
import {converse, wireOf} from './harness/wire.ts';

const otherBot = 'telegram:other_bot';

type Parked = {
  readonly id: string;
  readonly request: {readonly summary: string; readonly preview: object};
};

type Asked = {
  readonly code: string;
  readonly subject: {readonly id: string; readonly label: string};
  readonly source: string;
};

function cardsHome(
  model: {readonly settings: object},
  paired: readonly Account[],
  managementBot?: TelegramBot,
): string {
  return createHome({
    'config.json': configJson({
      project02: model.settings,
      connectors: {
        telegram: {
          config: {
            pairedUsers: pairedUsers(paired),
            ...(managementBot === undefined
              ? {}
              : {managementBotToken: managementBot.token}),
          },
        },
      },
    }),
    'character-data': {
      mira: {
        'config.json': configJson({
          plugins: {
            'reply-style': {enabled: true},
            'runtime.plugin': {enabled: true},
          },
          connectors: {telegram: {config: {botToken: miraBot.token}}},
        }),
      },
    },
  });
}

async function nextParked(events: Events): Promise<Parked> {
  return dataOf(await events.next(frameOf('confirmation_requested'))) as Parked;
}

/** The wall clock decides what a deadline has left as the card is written. */
function timeless(words: unknown): unknown {
  return typeof words === 'string'
    ? words.replace(/(?<=xpires in )\d+ minutes?/u, '…')
    : words;
}

function confirmationCard(
  pending: Parked,
  options: {readonly raisedOn?: string; readonly ended?: boolean} = {},
): string {
  return [
    `Mira wants to: ${pending.request.summary}` +
      (options.raisedOn === undefined
        ? ''
        : ` · raised on ${options.raisedOn}`),
    JSON.stringify(pending.request.preview, null, 2),
    ...(options.ended === true ? [] : ['Expires in …']),
  ].join('\n');
}

function pairingCard(asked: Asked, ended = false): string {
  return (
    `${asked.subject.label} wants to pair via ${asked.source} · code ${asked.code}` +
    (ended ? '' : ' · expires in …')
  );
}

function buttons(letter: 'c' | 'p', key: string): object {
  return {
    inline_keyboard: [
      [
        {text: 'Approve', callback_data: `${letter}:${key}:a`},
        {text: 'Deny', callback_data: `${letter}:${key}:d`},
      ],
    ],
  };
}

function cardBody(card: TelegramCall | undefined): object {
  return {...card?.body, text: timeless(card?.body['text'])};
}

function cardsIn(
  calls: readonly TelegramCall[],
  account: Account,
): readonly TelegramCall[] {
  return calls.filter(
    call =>
      call.method === 'sendMessage' &&
      call.body['chat_id'] === account.id &&
      call.body['reply_markup'] !== undefined,
  );
}

async function cardsSent(
  telegram: TelegramServer,
  bot: TelegramBot,
  account: Account,
  count: number,
) {
  return telegram.called(bot.token, calls => {
    const cards = cardsIn(calls, account);

    return cards.length >= count ? cards : undefined;
  });
}

function edited(
  telegram: TelegramServer,
  bot: TelegramBot,
  account: Account,
  messageId: number,
  text: string,
): Promise<TelegramCall> {
  return telegram.called(bot.token, calls =>
    calls.find(
      call =>
        call.method === 'editMessageText' &&
        call.body['chat_id'] === account.id &&
        call.body['message_id'] === messageId &&
        call.body['text'] === text,
    ),
  );
}

function toast(
  telegram: TelegramServer,
  bot: TelegramBot,
  press: {readonly update_id: number},
): Promise<TelegramCall> {
  return telegram.called(bot.token, calls =>
    calls.find(
      call =>
        call.method === 'answerCallbackQuery' &&
        call.body['callback_query_id'] === String(press.update_id),
    ),
  );
}

it("connectors.telegram-cards: a confirmation a bot's line raised is a card with Approve and Deny in that line's chat; a press answers the daemon, behind a line written while the card waits too, and is answered with the outcome; the turn goes on to its reply, the line after it is answered next, and the card is edited to how it ended, its buttons gone", async () => {
  const model = await startModelServer();
  const home = cardsHome(model, [alice]);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const telegram = await startTelegramServer([miraBot]);
  const run = connector(['--store', home], telegram.env);

  await run.printed(miraAnswers);
  model.answer(
    await asksForTone(wire, 'pirate'),
    reply('Arr.'),
    reply('Yo ho ho.'),
  );
  telegram.push(miraBot.token, messageFrom(alice, 1, 'Talk like a pirate.'));

  const pirate = await nextParked(events);
  const [card] = await cardsSent(telegram, miraBot, alice, 1);

  expect(cardBody(card)).toEqual({
    chat_id: alice.id,
    text: confirmationCard(pirate),
    reply_markup: buttons('c', pirate.id),
  });

  const sing = messageFrom(alice, 2, 'And sing.');
  const approve = pressOn(alice, card?.messageId ?? 0, `c:${pirate.id}:a`);

  telegram.push(miraBot.token, sing, approve);
  expect((await toast(telegram, miraBot, approve)).body).toEqual({
    callback_query_id: String(approve.update_id),
    text: 'Approved.',
  });
  await telegram.shows(miraBot.token, alice.id, 'Arr.');
  expect(
    (
      await edited(
        telegram,
        miraBot,
        alice,
        card?.messageId ?? 0,
        `${confirmationCard(pirate, {ended: true})} · approved`,
      )
    ).body,
  ).not.toHaveProperty('reply_markup');
  await telegram.shows(miraBot.token, alice.id, 'Yo ho ho.');
});

it('connectors.telegram-management-bot: the management bot posts what waits when it starts, every confirmation of the home as a card naming the surface it was raised on and every pairing request as a card naming the source its account wrote to, whose Approve pairs the account', async () => {
  const model = await startModelServer();
  const home = cardsHome(model, [alice], homeBot);
  const daemon = await startDaemon(home);
  const wire = wireOf(daemon);
  const events = await openEvents(daemon);
  const sayOnWeb = await converse(wire, 'mira');

  model.answer(await asksForTone(wire, 'pirate'), reply('Arr.'));

  const webTurn = sayOnWeb('Talk like a pirate.', 'web');
  const pending = await nextParked(events);
  const fromBob = (
    (await wire.pairingRequest('telegram', {
      subject: {id: String(bob.id), label: 'Bob (@bob)'},
      source: otherBot,
    })) as {readonly request: Asked}
  ).request;
  const telegram = await startTelegramServer([homeBot, miraBot]);
  const run = connector(['--store', home], telegram.env);

  await run.printed('Telegram: management bot @home_bot is on.');

  const waiting = await cardsSent(telegram, homeBot, alice, 2);

  expect(waiting.map(cardBody)).toEqual([
    {
      chat_id: alice.id,
      text: confirmationCard(pending, {raisedOn: 'web'}),
      reply_markup: buttons('c', pending.id),
    },
    {
      chat_id: alice.id,
      text: pairingCard(fromBob),
      reply_markup: buttons('p', fromBob.code),
    },
  ]);

  const bobsCard = waiting[1]?.messageId ?? 0;
  const approve = pressOn(alice, bobsCard, `p:${fromBob.code}:a`);

  telegram.push(homeBot.token, approve);
  expect((await toast(telegram, homeBot, approve)).body['text']).toBe(
    'Approved.',
  );
  await edited(
    telegram,
    homeBot,
    alice,
    bobsCard,
    `${pairingCard(fromBob, true)} · approved`,
  );
  expect(
    JSON.parse(readFileSync(join(home, 'config.json'), 'utf8')),
  ).toMatchObject({
    connectors: {
      telegram: {config: {pairedUsers: {[String(bob.id)]: 'Bob (@bob)'}}},
    },
  });

  await wire.answer(pending.id, 'denied');
  await webTurn;
});
