import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';

import {expect, type Locator, type Page} from '@playwright/test';

import {startDaemon} from '../conformance/harness/daemon.ts';
import {frameOf, openEvents} from '../conformance/harness/events.ts';
import {
  characterJson,
  chmod,
  configJson,
  createHome,
} from '../conformance/harness/home.ts';
import {
  calling,
  completion,
  finish,
  reply,
  startModelServer,
  undecided,
  visibleReply,
  type Answer,
} from '../conformance/harness/model-server.ts';
import {
  conversationOf,
  converse,
  saveConfig,
  sender,
  wireOf,
  type Wire,
} from '../conformance/harness/wire.ts';
import {test} from './fixture.ts';

type Asked = {readonly request: {readonly code: string}};

const mira = {scope: 'character', characterId: 'mira'} as const;
const alice = {id: '381940562', label: 'Alice (@alice)'};
const bob = {id: '987654321', label: 'Bob (@bob)'};

/** Mira's own settings switching Ask to Change Settings on, for a test of her asking to change one. */
const asking = {
  'character-data': {
    mira: {
      'config.json': configJson({plugins: {'runtime.plugin': {enabled: true}}}),
    },
  },
};

/** Mira on the model server. */
async function miraHome(
  seed: Parameters<typeof createHome>[0] = {},
  env: Readonly<Record<string, string>> = {},
) {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
    ...seed,
  });
  const daemon = await startDaemon(home, env);

  return {model, home, daemon, wire: wireOf(daemon)};
}

function composerFor(page: Page) {
  return page.getByRole('textbox', {name: 'Message Mira'});
}

async function send(page: Page, line: string): Promise<void> {
  await composerFor(page).fill(line);
  await composerFor(page).press('Enter');
}

/** Allow, on the card that asks. */
async function allowOn(card: Locator): Promise<void> {
  await card.getByRole('button', {name: 'Allow', exact: true}).click();
}

/** Within half a pixel: where boxes meet. */
const near = 0.5;

/**
 * The desktop app as the page in its main window meets it, put on the page
 * before it loads: an `invoke` that keeps every call and is granted the
 * system's permission.
 */
const desktopApp = `
  window.asked = [];
  window.__TAURI_INTERNALS__ = {
    invoke: (command, args) => {
      window.asked.push(args === undefined ? [command] : [command, args]);
      return Promise.resolve(
        command === 'plugin:notification|request_permission' ? 'granted' : null,
      );
    },
  };
`;

/**
 * Where the card in front sits against her last line, the message box,
 * the dock that holds it and the window, and whether its end is under its
 * words; none while it is not there.
 */
async function placeOf(
  page: Page,
): Promise<Readonly<Record<string, boolean>> | undefined> {
  const card = page.locator('.ask:not([aria-hidden])');
  const [shown, words, end, dock, line, box] = await Promise.all([
    card.boundingBox(),
    card.locator('.ask-words').boundingBox(),
    card.locator('.ask-end').boundingBox(),
    page.locator('.dock').boundingBox(),
    page.locator('.bubble-theirs').last().boundingBox(),
    page.locator('.composer').boundingBox(),
  ]);
  const size = page.viewportSize();

  if (
    shown === null ||
    words === null ||
    end === null ||
    dock === null ||
    line === null ||
    box === null ||
    size === null
  ) {
    return undefined;
  }

  const bottom = shown.y + shown.height;

  return {
    belowHerLine: shown.y + near >= line.y + line.height,
    aboveTheBox: bottom <= box.y + near,
    whole: shown.y + near >= dock.y && bottom <= dock.y + dock.height + near,
    inTheWindow:
      shown.x >= 0 &&
      shown.y >= 0 &&
      shown.x + shown.width <= size.width &&
      bottom <= size.height,
    answerUnderWords: end.y + near >= words.y + words.height,
  };
}

/**
 * Every word the dock's cards say of how an ask ended, on every frame
 * from now until the card in front is the one titled `title`.
 */
function saidUntil(page: Page, title: string): Promise<string[]> {
  return page.evaluate<string[]>(`new Promise(resolve => {
    const said = new Set();
    const look = () => {
      for (const words of document.querySelectorAll('.ask-said')) {
        said.add(words.textContent);
      }

      const front = document.querySelector('.ask:not([aria-hidden]) .ask-title');

      if (front !== null && front.textContent === ${JSON.stringify(title)}) {
        resolve([...said].filter(words => words !== ''));
      } else {
        requestAnimationFrame(look);
      }
    };

    look();
  })`);
}

/**
 * On every frame from now until the dock has opened and closed again,
 * where the chat's first line sits in the window.
 */
function firstLineWhileTheDockMoves(page: Page): Promise<number[]> {
  return page.evaluate<number[]>(`new Promise(resolve => {
    const first = document.querySelector('.messages .bubble');
    const dock = document.querySelector('.dock');
    const seen = [];
    let opened = false;
    const look = () => {
      seen.push(first.getBoundingClientRect().top);
      opened = opened || dock.getBoundingClientRect().height > 0;

      if (opened && dock.getBoundingClientRect().height === 0 && document.querySelector('.ask') === null) {
        resolve(seen);
      } else {
        requestAnimationFrame(look);
      }
    };

    look();
  })`);
}

/** The model asks to set Mira's tone, against the fingerprint her settings hand out now. */
async function asksForTone(wire: Wire, tone: string): Promise<Answer> {
  const view = (await wire.configView(mira)) as {
    readonly fingerprint: string;
  };

  return calling([
    'runtime_plugin_config_update',
    {
      pluginId: 'reply-style',
      fieldName: 'tone',
      operation: 'set',
      value: tone,
      expectedFingerprint: view.fingerprint,
    },
  ]);
}

test("page.chat-typing-and-second-tab: the printed address opens the page and the one character opens herself; a sent line is the person's bubble, her typing shows as three dots in a bubble of hers while her answer is held back and gives way to her whole message, and a second tab shows the same thread", async ({
  context,
  page,
}) => {
  const {model, daemon} = await miraHome();
  const held = model.hold();
  const typing = page.locator('.typing');

  await page.goto(daemon.url);
  await expect(
    page
      .getByRole('complementary', {name: 'Chats'})
      .getByRole('button', {name: /^Mira\b/u}),
  ).toContainText('ready');
  await send(page, 'Tell me about the sea.');
  await expect(composerFor(page)).toHaveValue('');
  await expect(page.locator('.bubble-own .bubble-text')).toHaveText(
    'Tell me about the sea.',
  );
  await held.arrived();
  await expect(typing).toHaveText('Mira is typing');
  await expect(typing.locator('.typing-dot')).toHaveCount(3);
  await expect(page.locator('.bubble-theirs')).toHaveCount(0);
  held.release(reply('The sea is wide.'));
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'The sea is wide.',
  ]);
  await expect(typing).toHaveCount(0);
  await expect(page.locator('[data-pending]')).toHaveCount(0);

  const second = await context.newPage();

  await second.goto(daemon.url);
  await expect(second.locator('.bubble-text')).toHaveText([
    'Tell me about the sea.',
    'The sea is wide.',
  ]);
});

test("page.chat-apps: a line from the page and her answer, then a line from Telegram and hers, read as a messaging app's: Telegram's name stands above the time where the conversation moved there, the person's Telegram bubble is in Telegram's colour, and her name stands above none of her bubbles", async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome();
  const fromTelegram = await sender(wire);

  model.answer(reply('Hello to you.'), reply('Hello from here too.'));
  await page.goto(daemon.url);
  await send(page, 'Hello.');
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Hello to you.',
  ]);

  const {conversationId} = await conversationOf(wire, 'mira');

  await fromTelegram({
    conversationId,
    text: 'Now from Telegram.',
    source: 'telegram:mira_bot',
    clientMessageId: 'telegram-1',
  });
  await expect(page.locator('.bubble-text')).toHaveText([
    'Hello.',
    'Hello to you.',
    'Now from Telegram.',
    'Hello from here too.',
  ]);

  const {messages} = (await wire.history(conversationId)) as {
    readonly messages: readonly unknown[];
  };
  const named = page.locator('.divider-app');
  const time = page.locator('.divider', {has: named}).locator('time');

  await expect(named).toHaveText(['Telegram']);
  // The time is the Telegram line's, as the daemon keeps it.
  expect(messages).toContainEqual(
    expect.objectContaining({
      clientMessageId: 'telegram-1',
      sentAt: await time.getAttribute('datetime'),
    }),
  );

  const [name, when] = await Promise.all([
    named.boundingBox(),
    time.boundingBox(),
  ]);

  expect(
    name !== null && when !== null && name.y + name.height <= when.y + near,
  ).toBe(true);
  await expect(
    page.locator('.bubble-own').filter({hasText: 'Now from Telegram.'}),
  ).toHaveCSS('background-color', 'rgb(15, 127, 176)');
  // Her name is said to a reader of the screen, and not drawn.
  await expect(page.locator('.bubble-theirs .visually-hidden')).toHaveText([
    'Mira:',
    'Mira:',
  ]);
});

test("page.translated: with a character who speaks another language, the person's bubble shows their words and under them what she read, hers her words and under them their translation, what is in her language marked with it; her message box asks for the person's own language; and her phone's Messages shows the person's line as she read it, marked with her language as hers is, with no translation anywhere", async ({
  context,
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({project02: model.settings}),
      characters: {
        kana: {
          'project02.character.json': characterJson('kana', 'Kana', {
            identity: {id: 'kana', displayName: 'Kana', language: 'ja'},
          }),
        },
      },
    }),
  );
  const composer = page.getByRole('textbox', {name: 'Message Kana'});
  const person = page.locator('.bubble-own');
  const her = page.locator('.bubble-theirs');

  model.answer(
    completion('お茶はいかが？'),
    reply('いただきます。'),
    completion('I would love some.'),
  );
  await page.goto(daemon.url);
  await page
    .getByRole('complementary', {name: 'Chats'})
    .getByRole('button', {name: /^Kana\b/u})
    .click();
  await expect(composer).toHaveAttribute(
    'placeholder',
    'Write in your own language',
  );
  await composer.fill('Would you like some tea?');
  await composer.press('Enter');
  await expect(her.locator('.bubble-translation')).toHaveText(
    'I would love some.',
  );
  await expect(her.locator('.bubble-text')).toHaveText('いただきます。');
  await expect(person.locator('.bubble-text')).toHaveText(
    'Would you like some tea?',
  );
  await expect(person.locator('.bubble-translation')).toHaveText(
    'お茶はいかが？',
  );
  // Only what is in her language says which it is.
  await expect(page.locator('.messages [lang]')).toHaveText([
    'お茶はいかが？',
    'いただきます。',
  ]);
  await expect(page.locator('.messages [lang="ja"]')).toHaveCount(2);

  for (const bubble of [person, her]) {
    const [words, translation] = await Promise.all([
      bubble.locator('.bubble-text').boundingBox(),
      bubble.locator('.bubble-translation').boundingBox(),
    ]);

    expect(
      words !== null &&
        translation !== null &&
        translation.y + near >= words.y + words.height,
    ).toBe(true);
  }

  const phone = await context.newPage();

  await phone.goto(`${daemon.origin}/?phone=kana#token=${daemon.token}`);
  await phone.getByRole('button', {name: 'Messages', exact: true}).click();
  await expect(phone.locator('.phone-thread .bubble-text')).toHaveText([
    'お茶はいかが？',
    'いただきます。',
  ]);
  await expect(phone.locator('.phone-thread [lang="ja"]')).toHaveCount(2);
  await expect(phone.locator('.bubble-translation')).toHaveCount(0);
});

test('page.own-turn: a moment of hers in which she says nothing shows nothing, one whose model fails raises no notice, and her message in a moment of her own appears in the open thread with no dots while she writes it', async ({
  context,
  page,
}) => {
  // Her heartbeat a quarter of an hour, at a minute of a tenth of a second.
  const {model, daemon} = await miraHome(
    {
      'character-data': {
        mira: {'config.json': configJson({project02: {heartbeat: '15m'}})},
      },
    },
    {PROJECT02_TEST_DURATIONS: 'minute=100'},
  );
  const events = await openEvents(daemon);
  const ownEnd = (status: string) =>
    events.next(
      frame =>
        frameOf('turn_completed', {status})(frame) &&
        !(frame.data ?? '').includes('"clientMessageId"'),
    );
  const texts = page.locator('.bubble-text');

  model.answer(reply('Tea first.'), reply('I hope the tea was good.'));
  await page.goto(daemon.url);
  await send(page, 'Morning.');
  await expect(texts).toHaveText(['Morning.', 'Tea first.']);
  // A thought of hers, then a moment the model server has no answer for.
  await ownEnd('completed');
  await ownEnd('rejected');

  const held = model.hold();

  await held.arrived();

  // A tab opened while she writes in her moment installs it, writing.
  const second = await context.newPage();

  await second.goto(daemon.url);
  await expect(second.locator('.bubble-text')).toHaveText([
    'Morning.',
    'Tea first.',
  ]);
  await expect(second.locator('.typing')).toHaveCount(0);
  held.release({
    chunks: [...visibleReply('The sea is calm today.'), finish('tool_calls')],
  });

  for (const tab of [page, second]) {
    await expect(tab.locator('.bubble-text')).toHaveText([
      'Morning.',
      'Tea first.',
      'The sea is calm today.',
    ]);
    await expect(tab.locator('.typing')).toHaveCount(0);
  }

  await expect(page.locator('main > .notice')).toHaveCount(0);
});

test("page.unread-count: with two characters, a message one writes while the other's chat is on screen puts her row first, with that message and 1 unread; a second tab opened then shows the same, and keeps it on her row once her chat opens there under Chat Info in a narrow window; closing Chat Info reads her chat and clears the count in both", async ({
  context,
  page,
}) => {
  // Nova's heartbeat a quarter of an hour, at a minute of a tenth of a
  // second; Mira's off, so only Nova writes first, and Mira's row comes
  // before hers until she does.
  const {model, daemon} = await miraHome(
    {
      characters: {
        nova: {'project02.character.json': characterJson('nova', 'Nova')},
      },
      'character-data': {
        mira: {'config.json': configJson({project02: {heartbeat: 'off'}})},
        nova: {'config.json': configJson({project02: {heartbeat: '15m'}})},
      },
    },
    {PROJECT02_TEST_DURATIONS: 'minute=100'},
  );
  const chatsIn = (tab: Page) =>
    tab.getByRole('complementary', {name: 'Chats'});
  const chatWith = (tab: Page, name: string) =>
    chatsIn(tab).getByRole('button', {name: new RegExp(`^${name}\\b`, 'u')});
  const first = (tab: Page) => chatsIn(tab).getByRole('listitem').first();
  const unread = (tab: Page) =>
    first(tab).getByRole('img', {name: '1 unread', exact: true});
  const moment = model.hold();

  await page.goto(daemon.url);
  // Opening her chat makes her thread, and her heartbeat starts.
  await chatWith(page, 'Nova').click();
  await expect(page.getByRole('textbox', {name: 'Message Nova'})).toBeVisible();
  await chatWith(page, 'Mira').click();
  await expect(composerFor(page)).toBeVisible();
  await moment.arrived();
  await expect(first(page)).toContainText('Mira');
  moment.release({
    chunks: [...visibleReply('Thinking of you.'), finish('tool_calls')],
  });

  await expect(first(page)).toContainText('Nova');
  await expect(first(page)).toContainText('Thinking of you.');
  await expect(unread(page)).toBeVisible();

  const second = await context.newPage();
  const info = second.getByRole('complementary', {name: 'Chat Info'});

  await second.setViewportSize({width: 900, height: 720});
  await second.goto(daemon.url);
  await expect(first(second)).toContainText('Nova');
  await expect(first(second)).toContainText('Thinking of you.');
  await expect(unread(second)).toBeVisible();

  await chatWith(second, 'Mira').click();
  await second
    .locator('.thread-header')
    .getByRole('button', {name: 'Mira', exact: true})
    .click();
  await expect(info).toBeVisible();
  await chatWith(second, 'Nova').click();
  await expect(second.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Thinking of you.',
  ]);
  await expect(chatWith(second, 'Nova')).toHaveAttribute(
    'aria-current',
    'true',
  );
  await expect(unread(second)).toBeVisible();

  await info.getByRole('button', {name: 'Close'}).click();

  for (const tab of [second, page]) {
    await expect(chatsIn(tab).getByRole('img', {name: /unread$/u})).toHaveCount(
      0,
    );
  }
});

test("page.notification: in the desktop app, a message of hers while the window is in front asks the app for nothing; with the window out of focus, her next asks it for the system's permission, then for one notification with her name and her words", async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome();
  const replies = page.locator('.bubble-theirs .bubble-text');

  await page.addInitScript(desktopApp);
  model.answer(reply('Hello to you.'), reply('I found the tea you like.'));
  await page.goto(daemon.url);
  await expect(composerFor(page)).toBeVisible();

  const say = await converse(wire, 'mira');

  await say('Hello.', 'hello');
  await expect(replies).toHaveText(['Hello to you.']);
  await page.evaluate("window.dispatchEvent(new Event('blur'))");
  await say('Any news?', 'news');
  await expect(replies).toHaveText([
    'Hello to you.',
    'I found the tea you like.',
  ]);
  await expect
    .poll(() => page.evaluate<unknown>('window.asked'))
    .toEqual([
      ['plugin:notification|request_permission'],
      [
        'plugin:notification|notify',
        {options: {title: 'Mira', body: 'I found the tea you like.'}},
      ],
    ]);
});

test("page.chat-mute: with two characters, the person mutes Mira's chat in Chat Info, and the switch turns on; with Nova's chat open and the window out of focus, Mira's next message brings her row the bell and the unread dot, with no number, and asks the app for no notification", async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome({
    characters: {
      nova: {'project02.character.json': characterJson('nova', 'Nova')},
    },
  });
  const chatWith = (name: string) =>
    page
      .getByRole('complementary', {name: 'Chats'})
      .getByRole('button', {name: new RegExp(`^${name}\\b`, 'u')});
  const mute = page
    .getByRole('complementary', {name: 'Chat Info'})
    .getByRole('switch', {name: 'Mute'});
  const hers = chatWith('Mira');

  await page.addInitScript(desktopApp);
  model.answer(reply('I found the tea you like.'));
  await page.goto(daemon.url);
  await hers.click();
  await page
    .locator('.thread-header')
    .getByRole('button', {name: 'Mira', exact: true})
    .click();
  await mute.click();
  await expect(mute).toBeChecked();
  await chatWith('Nova').click();
  await expect(page.getByRole('textbox', {name: 'Message Nova'})).toBeVisible();
  await page.evaluate("window.dispatchEvent(new Event('blur'))");

  const say = await converse(wire, 'mira');

  await say('Any news?', 'news');
  await expect(hers).toContainText('I found the tea you like.');
  await expect(
    hers.getByRole('img', {name: 'Unread', exact: true}),
  ).toBeVisible();
  await expect(
    hers.getByRole('img', {name: 'Muted', exact: true}),
  ).toBeVisible();
  await expect(hers.getByRole('img', {name: /^\d+ unread$/u})).toHaveCount(0);
  expect(await page.evaluate<unknown>('window.asked')).toEqual([]);
});

test('page.reconnect-same-address: once the daemon stops the page says Connecting… and keeps the thread; once another starts on the home it is back on the same address by itself, and the next line is answered without a click', async ({
  page,
}) => {
  // Nova beside her: with two characters on, no thread opens itself, so a
  // restart cannot hide behind one.
  const {model, home, daemon} = await miraHome({
    characters: {
      nova: {'project02.character.json': characterJson('nova', 'Nova')},
    },
  });
  const replies = page.locator('.bubble-theirs .bubble-text');

  model.answer(reply('Hello to you.'), reply('Again, hello.'));
  await page.goto(daemon.url);
  await expect(page.getByText('Pick a character.')).toBeVisible();
  await page.getByRole('button', {name: /^Mira\b/u}).click();
  await send(page, 'Hello.');
  await expect(replies).toHaveText(['Hello to you.']);

  daemon.signal('SIGINT');
  expect(await daemon.exit()).toBe(0);
  await expect(page.getByText('Connecting…')).toBeVisible();
  await expect(replies).toHaveText(['Hello to you.']);

  const restarted = await startDaemon(home);

  expect(restarted.url).toBe(daemon.url);
  await expect(page.getByText('Connecting…')).toHaveCount(0);
  await expect(replies).toHaveText(['Hello to you.']);
  await send(page, 'Again.');
  await expect(replies).toHaveText(['Hello to you.', 'Again, hello.']);
});

test("page.confirmation-card: her ask to change one of her settings waits on a card above the message box that says it in her settings page's words; Allow lets her turn finish, and one her stop cancels goes and is said once, naming her", async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome(asking);
  const card = page.getByRole('group', {
    name: 'Mira wants to change her Reply Style',
  });
  const replies = page.locator('.bubble-theirs .bubble-text');

  await page.goto(daemon.url);
  model.answer(await asksForTone(wire, 'warm'), reply('Warmly, then.'));
  await send(page, 'Be warm.');
  await expect(card).toHaveAccessibleDescription('Tone: Neutral → Warm.');
  await allowOn(card);
  await expect(replies).toHaveText(['Warmly, then.']);
  await expect(card).toHaveCount(0);

  // Switched off while a card waits: the card goes, and the turn finishes
  // on the model's word that nothing was changed.
  model.answer(await asksForTone(wire, 'formal'), reply('As you were.'));
  await send(page, 'Be formal.');
  await expect(card).toHaveAccessibleDescription('Tone: Warm → Formal.');
  await saveConfig(wire, mira, {
    kind: 'set',
    path: 'project02.enabled',
    value: false,
  });
  await expect(card).toHaveCount(0);
  await expect(replies).toHaveText(['Warmly, then.', 'As you were.']);
  await expect(page.locator('main > .notice')).toHaveText([
    'Mira: A confirmation was cancelled when the character stopped.',
  ]);
});

test("page.pairing-card: someone new asking on a connector waits on a card that says who, where they wrote and the code; an approval the home cannot take keeps it and says why, Allow says Allowed and puts the account in the home's pairedUsers, and one nobody answers says Expired and is said once", async ({
  page,
}) => {
  // Long enough for a person to answer one, short enough to wait out.
  const {home, daemon, wire} = await miraHome(
    {},
    {PROJECT02_TEST_DURATIONS: 'pairing=5000'},
  );
  const cardOf = (label: string) =>
    page.getByRole('group', {name: `${label} wants to pair on Telegram`});
  const notices = page.locator('main > .notice');

  await page.goto(daemon.url);
  // Her thread opens itself, which writes into the home: it is open before
  // the home refuses the approval's write.
  await expect(composerFor(page)).toBeVisible();

  const forAlice = (await wire.pairingRequest('telegram', {
    subject: alice,
    source: 'telegram:mira_bot',
  })) as Asked;
  const card = cardOf(alice.label);

  await expect(card).toHaveAccessibleDescription(
    `Wrote to @mira_bot. Code ${forAlice.request.code}.`,
  );
  chmod(home, 0o500);

  try {
    await allowOn(card);
    await expect(notices).toContainText(join(home, 'config.json'));
  } finally {
    chmod(home, 0o700);
  }

  await allowOn(card);
  await expect(card).toContainText('Allowed');
  await expect(notices).toHaveCount(0);
  expect(await wire.connectorConfig('telegram')).toMatchObject({
    home: {values: {pairedUsers: {[alice.id]: alice.label}}},
  });

  // Asked while the answer to the first still shows, it takes the spot.
  const forBob = (await wire.pairingRequest('telegram', {
    subject: bob,
    source: 'telegram:mira_bot',
  })) as Asked;

  await expect(cardOf(bob.label)).toBeVisible();
  await expect(cardOf(bob.label)).toContainText('Expired');
  await expect(notices).toHaveText([
    `A pairing request expired before it was answered: ${bob.label}, code ${forBob.request.code}.`,
  ]);
  await expect(cardOf(bob.label)).toHaveCount(0);
});

test('page.ask-place: what she asks waits on a card under her last line and above the message box, whole inside the window, its answer under its words in a narrow one; her row among the characters says she is asking until it is answered', async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome(asking);
  const card = page.getByRole('group', {
    name: 'Mira wants to change her Reply Style',
  });
  const herRow = page
    .getByRole('complementary', {name: 'Chats'})
    .getByRole('listitem')
    .filter({hasText: 'Mira'});
  const inPlace = {
    belowHerLine: true,
    aboveTheBox: true,
    whole: true,
    inTheWindow: true,
  };

  model.answer(reply('Hello to you.'));
  await page.goto(daemon.url);
  await send(page, 'Hello.');
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Hello to you.',
  ]);
  model.answer(await asksForTone(wire, 'warm'), reply('Warmly, then.'));
  await send(page, 'Be warm.');
  await expect(card).toBeVisible();
  await expect(herRow).toContainText('Asking you…');
  await expect
    .poll(() => placeOf(page))
    .toEqual({...inPlace, answerUnderWords: false});

  await page.setViewportSize({width: 420, height: 760});
  await expect
    .poll(() => placeOf(page))
    .toEqual({...inPlace, answerUnderWords: true});

  await allowOn(card);
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Hello to you.',
    'Warmly, then.',
  ]);
  await expect(herRow).not.toContainText('Asking you…');
});

test('page.asks-one-spot: what waits is answered one at a time in one spot above the message box, another behind it as an edge; once the first is answered it says Allowed, and the next takes its place', async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome(asking);
  const dock = page.locator('.dock');
  const hers = page.getByRole('group', {
    name: 'Mira wants to change her Reply Style',
  });
  const alices = `${alice.label} wants to pair on Telegram`;

  await page.goto(daemon.url);
  model.answer(await asksForTone(wire, 'warm'), reply('Warmly, then.'));
  await send(page, 'Be warm.');
  await expect(hers).toBeVisible();
  await wire.pairingRequest('telegram', {
    subject: alice,
    source: 'telegram:mira_bot',
  });
  await expect(dock).toHaveAttribute('data-edges', '1');
  await expect(page.getByRole('group', {name: /wants to/u})).toHaveCount(1);

  const said = saidUntil(page, alices);

  await allowOn(hers);
  expect(await said).toEqual(['Allowed']);
  await expect(page.getByRole('group', {name: alices})).toBeVisible();
  await expect(dock).toHaveAttribute('data-edges', '0');
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Warmly, then.',
  ]);
});

test('page.ask-while-reading: in a chat scrolled up to read, the line at the top stays where it is while a card opens above the message box and while it closes as her reply arrives', async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome(asking);
  const say = await converse(wire, 'mira');
  const messages = page.locator('.messages');
  const card = page.getByRole('group', {
    name: 'Mira wants to change her Reply Style',
  });

  for (const at of Array.from({length: 15}, (_, line) => String(line + 1))) {
    model.answer(reply(`Reply ${at}.`));
    await say(`Line ${at}.`, `line-${at}`);
  }

  await page.goto(daemon.url);
  await expect(page.locator('.bubble-text')).toHaveCount(30);
  // Scrolled up as a person scrolls: the wheel, over the chat.
  await messages.hover();
  await page.mouse.wheel(0, -10_000);
  await expect
    .poll(() =>
      page.evaluate<number>("document.querySelector('.messages').scrollTop"),
    )
    .toBe(0);

  const firstLine = firstLineWhileTheDockMoves(page);

  model.answer(await asksForTone(wire, 'warm'), reply('Warmly, then.'));
  await send(page, 'Be warm.');
  await allowOn(card);

  const [where, ...since] = await firstLine;

  expect(since.filter(top => top !== where)).toEqual([]);
  await expect(page.locator('.bubble-theirs .bubble-text').last()).toHaveText(
    'Warmly, then.',
  );
});

test("page.line-status: under the person's newest message one line says how far it got, Delivered while it waits for her, then Read with the time her turn took it in, and stays under it when her answer arrives", async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome();
  const held = model.hold();
  const status = page.locator('.bubble-status');
  const under = (text: string) =>
    page.locator(
      `.bubble-own:has-text(${JSON.stringify(text)}) + .bubble-status`,
    );

  await page.goto(daemon.url);
  await send(page, 'Morning.');
  await held.arrived();
  await expect(under('Morning.').locator('b')).toHaveText('Read');
  // Her turn holds at the model, so the next line waits unread in her chat.
  await send(page, 'Tea?');
  await expect(under('Tea?')).toHaveText('Delivered');
  await expect(status).toHaveCount(1);
  model.answer(reply('Tea, always.'));
  held.release(reply('Morning, Sam.'));
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Morning, Sam.',
    'Tea, always.',
  ]);

  const {conversationId} = await conversationOf(wire, 'mira');
  const {messages} = (await wire.history(conversationId)) as {
    readonly messages: readonly {
      readonly text: string;
      readonly sentAt: string;
      readonly readAt?: string;
    }[];
  };
  const tea = messages.find(message => message.text === 'Tea?');

  expect(tea?.readAt).not.toBe(tea?.sentAt);
  await expect(status).toHaveCount(1);
  await expect(under('Tea?').locator('b')).toHaveText('Read');
  // The time is when her turn took the line in, as the daemon keeps it.
  await expect(under('Tea?').locator('time')).toHaveAttribute(
    'datetime',
    tea?.readAt ?? '',
  );
  await expect(under('Tea?').locator('time')).toHaveText(/\d/u);
  await expect(
    page.locator('.bubble-status + .bubble-theirs .bubble-text'),
  ).toHaveText('Morning, Sam.');
});

test('page.line-left: a line she leaves for later says Read under it, and nothing else: no message of hers comes for it and the page raises no notice', async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome();
  const fromTelegram = await sender(wire);

  model.answer(calling(['answer_later', {}]), reply('Hello from here.'));
  await page.goto(daemon.url);
  await send(page, 'Busy?');
  await expect(page.locator('.bubble-status b')).toHaveText('Read');

  // A line from her other app after it, and her answer: once the page
  // shows them, it has heard how her turn on the first one ended.
  const {conversationId} = await conversationOf(wire, 'mira');

  await fromTelegram({
    conversationId,
    text: 'Hello?',
    source: 'telegram:mira_bot',
    clientMessageId: 'telegram-1',
  });
  await expect(page.locator('.bubble-text')).toHaveText([
    'Busy?',
    'Hello?',
    'Hello from here.',
  ]);
  await expect(page.locator('main > .notice')).toHaveCount(0);
});

test('page.rejected-line-kept: a line the post refuses, one that could not be put into her language, stays Not Delivered with the reason as a notice, to take back: pressing it puts it back in the message box', async ({
  page,
}) => {
  // Nova lives in no world, so the post's is the one translation asked for.
  const {model, daemon} = await miraHome({
    characters: {
      nova: {
        'project02.character.json': characterJson('nova', 'Nova', {
          identity: {id: 'nova', displayName: 'Nova', language: 'ja'},
        }),
      },
    },
  });
  const composer = page.getByRole('textbox', {name: 'Message Nova'});

  model.answer({
    status: 400,
    body: {error: {message: 'No translations today.'}},
  });
  await page.goto(daemon.url);
  await page.getByRole('button', {name: /^Nova\b/u}).click();
  await composer.fill('Say something.');
  await composer.press('Enter');
  await expect(page.locator('main > .notice')).toHaveText([
    'Nova: Your message did not reach Nova, because it could not be put into her language: NVIDIA provider error: No translations today.',
  ]);
  await expect(page.locator('.bubble-status')).toHaveText('Not Delivered');
  await expect(composer).toHaveValue('');
  await page
    .getByRole('button', {name: /^Put back in the message box: Say something/u})
    .click();
  await expect(composer).toHaveValue('Say something.');
});

test('page.refused-line-not-delivered: a line the daemon refuses before any turn, longer than it takes, stays in the thread as Not Delivered with its reason as a notice, and pressing it puts it back in the message box', async ({
  page,
}) => {
  const {daemon} = await miraHome();
  // As long as a paste can be: the daemon refuses it before any turn
  // runs, so the line never reached her.
  const tooLong = 'x'.repeat(17 * 1024);

  await page.goto(daemon.url);
  await send(page, tooLong);
  await expect(page.locator('main > .notice')).toContainText(
    'Mira: The message: a line is at most',
  );
  await expect(page.locator('.bubble-status')).toHaveText('Not Delivered');
  await expect(composerFor(page)).toHaveValue('');
  await page
    .getByRole('button', {name: /^Put back in the message box: x/u})
    .click();
  await expect(composerFor(page)).toHaveValue(tooLong);
  await expect(composerFor(page)).toBeFocused();
  await expect(page.locator('[data-pending]')).toHaveCount(0);
});

test('page.history-pages: the newest page of the history is the thread, and an earlier page goes in front of it once, keeping what arrived live', async ({
  page,
}) => {
  const {model, daemon, wire} = await miraHome();
  const say = await converse(wire, 'mira');
  // A page holds a hundred messages: fifty-one turns are a page and two more.
  const turns = Array.from(
    {length: 51},
    (_, at) => [`Line ${String(at + 1)}.`, `Reply ${String(at + 1)}.`] as const,
  );
  const texts = page.locator('.bubble-text');
  const earlier = page.getByRole('button', {name: 'Load earlier'});

  for (const [at, [line, answer]] of turns.entries()) {
    model.answer(reply(answer));
    await say(line, `line-${String(at + 1)}`);
  }

  await page.goto(daemon.url);
  await expect(texts).toHaveText(turns.flat().slice(2));
  model.answer(reply('Reply 52.'));
  await send(page, 'Line 52.');
  await expect(texts).toHaveText([
    ...turns.flat().slice(2),
    'Line 52.',
    'Reply 52.',
  ]);
  await earlier.click();
  await expect(texts).toHaveText([...turns.flat(), 'Line 52.', 'Reply 52.']);
  await expect(earlier).toHaveCount(0);
});

test("page.notices: another surface's turn that failed, a page of the thread that could not be read and an address the daemon refuses are each said without erasing what the page shows, and the person's next act spends a notice", async ({
  page,
}) => {
  const {model, home, daemon, wire} = await miraHome();
  const texts = page.locator('.bubble-text');
  const notices = page.locator('main > .notice');

  await page.goto(daemon.url);
  model.answer(reply('Hi.'));
  await send(page, 'Hello.');
  await expect(texts).toHaveText(['Hello.', 'Hi.']);

  const {conversationId} = await conversationOf(wire, 'mira');
  const fromThePhone = await sender(wire);

  model.answer(...undecided());

  const elsewhere = (await fromThePhone({
    conversationId,
    text: 'From the phone.',
    source: 'telegram',
    clientMessageId: 'phone',
  })) as {readonly message: string};

  await expect(notices).toHaveText([`Mira: ${elsewhere.message}`]);
  await expect(texts).toHaveText(['Hello.', 'Hi.', 'From the phone.']);

  // Opening her again is the person's act, and the page it asks for fails.
  await page.route('**/api/conversations/*/messages*', route => route.abort());
  await page
    .getByRole('complementary', {name: 'Chats'})
    .getByRole('button', {name: /^Mira\b/u})
    .click();
  await expect(page.locator('.thread .notice')).toContainText(
    'could not be reached',
  );
  await expect(notices).toHaveCount(0);
  await expect(texts).toHaveText(['Hello.', 'Hi.', 'From the phone.']);
  await page.unroute('**/api/conversations/*/messages*');

  // The daemon comes back on the address under another token.
  await composerFor(page).fill('Not sent yet.');
  daemon.signal('SIGINT');
  expect(await daemon.exit()).toBe(0);

  const record = join(home, 'daemon.json');

  writeFileSync(
    record,
    JSON.stringify({
      ...(JSON.parse(readFileSync(record, 'utf8')) as object),
      token: 'another-token',
    }),
  );
  await startDaemon(home);
  await expect(page.getByRole('alert')).toContainText(
    'This address does not work: open the one project02 serve printed, or open the app again.',
  );
  await expect(texts).toHaveText(['Hello.', 'Hi.', 'From the phone.']);
  await expect(composerFor(page)).toHaveValue('Not sent yet.');
});
