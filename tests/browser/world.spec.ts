import {expect, type Locator, type Page} from '@playwright/test';

import {startDaemon, type Daemon} from '../conformance/harness/daemon.ts';
import {
  characterJson,
  configJson,
  createHome,
  pluginJs,
  worldJson,
} from '../conformance/harness/home.ts';
import {
  calling,
  completion,
  reply,
  startModelServer,
  type ModelServer,
} from '../conformance/harness/model-server.ts';
import {converse, wireOf} from '../conformance/harness/wire.ts';
import {test} from './fixture.ts';

test.use({locale: 'en-US', timezoneId: 'UTC'});

/** Her world's address on the daemon: the page's own, naming her, the token in its fragment. */
function worldOf(daemon: Daemon, characterId: string): string {
  return `${daemon.origin}/?world=${encodeURIComponent(characterId)}#token=${daemon.token}`;
}

/** A home where Mira, whose package brings The Port, answers through `model`, and Nova, whose package brings no world; their heartbeats off. */
function portHome(model: ModelServer): string {
  const quiet = {'config.json': configJson({project02: {heartbeat: 'off'}})};

  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      nova: {'project02.character.json': characterJson('nova', 'Nova')},
    },
    'character-data': {mira: quiet, nova: quiet},
  });
}

/** The world Kana lives in, in her language: her room, with a bed in it, and a café. */
const minato = {
  id: 'minato',
  name: '港町',
  places: [
    {
      id: 'heya',
      name: '部屋',
      icon: 'bed',
      tint: 'indigo',
      things: [{name: 'ベッド', icon: 'bed', tint: 'indigo'}],
    },
    {id: 'kissa', name: '喫茶店', icon: 'cup', tint: 'brown'},
  ],
};

/** Minato's names in English, in the order her translator is asked for them: the world's, then each place's and its things'. */
const inEnglish = completion(
  JSON.stringify(['The Harbour Town', 'Her Room', 'Bed', 'The Café']),
);

/** A home where Kana, whose package says she speaks Japanese, lives in Minato and answers through `model`, her heartbeat off. */
function minatoHome(model: ModelServer): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      kana: {
        'project02.character.json': characterJson('kana', 'Kana', {
          identity: {id: 'kana', displayName: 'Kana', language: 'ja'},
          world: 'minato',
        }),
      },
    },
    worlds: {minato: {'project02.world.json': worldJson(minato)}},
    'character-data': {
      kana: {'config.json': configJson({project02: {heartbeat: 'off'}})},
    },
  });
}

/** A home where Ada lives in The Hollow, a lake, whose fishing leaves a trout there the first time her world is read; her heartbeat off. */
function hollowHome(model: ModelServer): string {
  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      ada: {
        'project02.character.json': characterJson('ada', 'Ada', {
          world: 'the-hollow',
        }),
      },
    },
    worlds: {
      'the-hollow': {
        'project02.world.json': worldJson({
          id: 'the-hollow',
          name: 'The Hollow',
          places: [{id: 'lake', name: 'The Lake', icon: 'leaf', tint: 'blue'}],
        }),
        plugins: {
          'fishing.js': pluginJs(
            'fishing',
            'Fishing',
            'export function began() {\n' +
              "  world.things.put({place: 'lake', name: 'Trout', kind: 'food', icon: 'fish', tint: 'orange'});\n" +
              '}',
            {things: true},
          ),
        },
      },
    },
    'character-data': {
      ada: {'config.json': configJson({project02: {heartbeat: 'off'}})},
    },
  });
}

/** Whether what `upper` finds is drawn whole above what `lower` finds. */
async function above(upper: Locator, lower: Locator): Promise<boolean> {
  const [top, bottom] = await Promise.all([
    upper.boundingBox(),
    lower.boundingBox(),
  ]);

  return (
    top !== null && bottom !== null && bottom.y + 0.5 >= top.y + top.height
  );
}

/** Her chat, opened from the roster. */
async function chatWith(page: Page, name: string): Promise<void> {
  await page
    .getByRole('complementary', {name: 'Characters'})
    .getByRole('button', {name: new RegExp(`^${name}\\b`, 'u')})
    .click();
  await expect(
    page.getByRole('textbox', {name: `Message ${name}`}),
  ).toBeVisible();
}

/** A tab of her world's window. */
function tab(page: Page, name: string) {
  return page
    .getByRole('navigation', {name: 'Her world'})
    .getByRole('button', {name});
}

/** The lines of the section headed `header`, each its words, who said to a reader of the screen. */
function linesUnder(page: Page, header: string) {
  return page
    .locator('.ui-section')
    .filter({has: page.getByRole('heading', {name: header, exact: true})})
    .locator('.world-name');
}

test("page.world-button: her chat's Her World opens her world's window and is pressed while it shows her world, which is named in its title; closing the window leaves it plain; a browser that blocks the window is told what to allow; a character whose package brings no world has no such button, and her world's address says so in its place", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const button = page.getByRole('button', {name: 'Her World'});

  await page.goto(daemon.url);
  await chatWith(page, 'Mira');
  await expect(button).toHaveAttribute('aria-pressed', 'false');

  const [world] = await Promise.all([
    page.waitForEvent('popup'),
    button.click(),
  ]);

  await expect(world).toHaveURL(worldOf(daemon, 'mira'));
  await expect(world).toHaveTitle('The Port');
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await Promise.all([
    world.waitForEvent('close'),
    // The click closes the very window it is made in, which may be gone
    // before the click is said to have landed: only then is that no failure.
    world
      .getByRole('button', {name: 'Close her world'})
      .click()
      .catch((error: unknown) => {
        if (!world.isClosed()) {
          throw error;
        }
      }),
  ]);
  await expect(button).toHaveAttribute('aria-pressed', 'false');

  // A browser that blocks the window answers its opening with nothing.
  await page.evaluate('void (window.open = () => null)');
  await button.click();
  await expect(page.locator('main > .notice')).toHaveText([
    "This browser blocked her world's window. Allow pop-ups for this page, then click Her World again.",
  ]);

  await chatWith(page, 'Nova');
  await expect(page.getByRole('button', {name: /^Her Phone/u})).toBeVisible();
  await expect(button).toHaveCount(0);

  await page.goto(worldOf(daemon, 'nova'));
  await expect(page.getByRole('status')).toHaveText('Nova has no world.');
});

test("page.world-now: her world's Now says where she is, since when, and what is there, and follows her when she goes somewhere", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const say = await converse(wireOf(daemon), 'mira');
  const here = page.locator('.world-cards > .ui-card');

  await page.goto(worldOf(daemon, 'mira'));
  await expect(page.getByRole('img', {name: 'Mira lives here'})).toBeVisible();
  await expect(here.getByRole('button')).toHaveText(['The Flat']);
  await expect(here.locator('.world-living .world-name')).toHaveText(['Mira']);
  await expect(here.locator('.world-living .ui-value')).toHaveText([
    /^since \d/u,
  ]);
  await expect(here.locator('.ui-token')).toHaveText([
    'Kitchen table',
    'Tin of pencils',
    'Teapot',
    'Bed',
    'Bike',
  ]);

  model.answer(calling(['world_go', {place: 'studio'}]), reply('Off to work.'));
  await say('Where are you off to?', 'where');
  await expect(here.getByRole('button')).toHaveText(['The Studio']);
  await expect(here.locator('.ui-token')).toHaveText([
    'Printing machines',
    'Proofs',
  ]);
  await expect(linesUnder(page, 'Lately')).toHaveText([
    'Mira: Went to The Studio',
  ]);
});

test('page.world-leave: the person leaves her a thing where she is, as a gift at first: it is there, not seen yet, waiting on Now and among the things of its place; after her next turn there, she has seen it', async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const say = await converse(wireOf(daemon), 'mira');
  const sheet = page.getByRole('dialog', {name: 'Leave Something'});
  const waiting = page.getByRole('button', {
    name: 'A jar of honey Not seen yet',
  });

  await page.goto(worldOf(daemon, 'mira'));
  await page.getByRole('button', {name: 'Leave Something'}).click();
  await expect(sheet.getByRole('button', {name: 'Gift'})).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(
    sheet.getByRole('button', {name: 'The Flat', exact: true}),
  ).toHaveAttribute('aria-pressed', 'true');
  await expect(
    sheet.getByRole('button', {name: 'Leave It in The Flat'}),
  ).toBeDisabled();

  await sheet.getByRole('textbox', {name: 'What it is'}).fill('A jar of honey');
  await sheet.getByRole('button', {name: 'Food'}).click();
  await sheet
    .getByRole('textbox', {name: 'A note with it'})
    .fill('For your toast.');
  await sheet.getByRole('button', {name: 'Leave It in The Flat'}).click();
  await expect(sheet).toHaveCount(0);
  await expect(waiting).toBeVisible();
  await expect(page.locator('.world-cards .ui-token')).toContainText([
    'A jar of honey',
  ]);

  await tab(page, 'Places').click();
  await page.getByRole('button', {name: /^The Flat/u}).click();
  await expect(waiting).toBeVisible();

  model.answer(reply('Honey!'));
  await say('Look on the table.', 'look');
  await expect(
    page.getByRole('button', {name: 'A jar of honey'}),
  ).toBeVisible();
  await expect(page.getByText('Not seen yet')).toHaveCount(0);
  await tab(page, 'Now').click();
  await expect(
    page.getByRole('heading', {name: 'Waiting to Be Found'}),
  ).toHaveCount(0);
});

test("page.world-enough: food the person leaves is enough for once, or for as many times as the sheet's stepper counts, back at once when a kind that does not run out is chosen; its card says how many times it is enough for", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const sheet = page.getByRole('dialog', {name: 'Leave Something'});
  const enough = sheet.getByRole('group', {name: 'Enough For'});
  const less = enough.getByRole('button', {name: 'Less'});
  const more = enough.getByRole('button', {name: 'More'});
  const times = enough.locator('b');

  await page.goto(worldOf(daemon, 'mira'));
  await page.getByRole('button', {name: 'Leave Something'}).click();
  await sheet.getByRole('textbox', {name: 'What it is'}).fill('Soup');
  await expect(enough).toHaveCount(0);
  await sheet.getByRole('button', {name: 'Food'}).click();
  await expect(times).toHaveText('Once');
  await expect(less).toBeDisabled();
  await more.click();
  await more.click();
  await more.click();
  await expect(times).toHaveText('4 Times');

  await sheet.getByRole('button', {name: 'Gift'}).click();
  await expect(enough).toHaveCount(0);
  await sheet.getByRole('button', {name: 'Food'}).click();
  await expect(times).toHaveText('Once');
  await more.click();
  await more.click();
  await less.click();
  await expect(times).toHaveText('2 Times');
  await sheet.getByRole('button', {name: 'Leave It in The Flat'}).click();
  await expect(sheet).toHaveCount(0);

  await page.getByRole('button', {name: 'Soup Not seen yet'}).click();
  await expect(
    page.getByRole('dialog', {name: 'Soup'}).locator('.world-fact'),
  ).toHaveText([
    'WhereThe Flat',
    /^Left byYou, \d/u,
    'Seen by MiraNot yet',
    'Enough For2 times',
  ]);
});

test("page.world-busy: her row says in a badge what she started, its first letter a capital, then that she sleeps, on Now and on her place's page, and the journal has each", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const say = await converse(wireOf(daemon), 'mira');
  const badge = page.locator('.world-living .ui-badge');

  await page.goto(worldOf(daemon, 'mira'));
  await expect(page.locator('.world-living .world-name')).toHaveText(['Mira']);
  await expect(badge).toHaveCount(0);

  model.answer(
    calling(['world_do', {what: 'drawing by the window'}]),
    reply('Drawing.'),
  );
  await say('What are you up to?', 'up');
  await expect(badge).toHaveText(['Drawing by the window']);
  await expect(linesUnder(page, 'Lately')).toHaveText([
    'Mira: Started drawing by the window',
  ]);

  model.answer(calling(['world_sleep', {}]), reply('Night.'));
  await say('Tired?', 'tired');
  await expect(badge).toHaveText(['Asleep']);
  await expect(linesUnder(page, 'Lately')).toHaveText([
    'Mira: Went to sleep',
    'Mira: Started drawing by the window',
  ]);

  await tab(page, 'Places').click();
  await page.getByRole('button', {name: /^The Flat/u}).click();
  await expect(badge).toHaveText(['Asleep']);
});

test("page.world-thing: a thing's card says what it is, its note, where it is, whom it is from and whether she has seen it, or the world it came with; removing it takes two presses, Cancel keeping it, and it is gone", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const card = page.getByRole('dialog', {name: 'A jar of honey'});
  const remove = card.getByRole('button', {name: 'Remove from The Port'});

  await wireOf(daemon).leaveThing('mira', {
    name: 'A jar of honey',
    kind: 'food',
    place: 'flat',
    note: 'For your toast.',
  });
  await page.goto(worldOf(daemon, 'mira'));
  await page.getByRole('button', {name: 'A jar of honey Not seen yet'}).click();
  await expect(card.locator('.world-note')).toHaveText('For your toast.');
  await expect(card.locator('.world-fact')).toHaveText([
    'WhereThe Flat',
    /^Left byYou, \d/u,
    'Seen by MiraNot yet',
    'Enough For1 time',
  ]);

  await remove.click();
  await card.getByRole('button', {name: 'Cancel'}).click();
  await remove.click();
  await card.getByRole('button', {name: 'Remove', exact: true}).click();
  await expect(card).toHaveCount(0);
  await expect(
    page.getByRole('heading', {name: 'Waiting to Be Found'}),
  ).toHaveCount(0);
  await expect(linesUnder(page, 'Lately')).toHaveText([
    'You: Removed A jar of honey',
    'You: Left A jar of honey',
  ]);

  await page.getByRole('button', {name: 'The Flat'}).click();
  await expect(page.getByRole('button', {name: 'A jar of honey'})).toHaveCount(
    0,
  );
  await page.getByRole('button', {name: 'Teapot'}).click();
  await expect(
    page.getByRole('dialog', {name: 'Teapot'}).locator('.world-fact'),
  ).toHaveText(['WhereThe Flat', 'Came withThe Port']);
});

test('page.world-place-remove: the page of a place her world did not come with ends with Remove from her world, and that of one it came with does not; its sheet says what goes with it, Cancel keeps it, and Remove takes it away with what is in it, back on Places, the journal saying the person removed it', async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const say = await converse(wireOf(daemon), 'mira');
  const remove = page.getByRole('button', {name: 'Remove from The Port'});
  const sheet = page.getByRole('dialog', {name: 'The Shed'});

  model.answer(
    calling(['world_go', {place: 'The Shed'}]),
    calling(['world_make', {name: 'Rake'}]),
    calling(['world_go', {place: 'flat'}]),
    reply('Back home.'),
  );
  await say('What are you up to?', 'up');
  await page.goto(worldOf(daemon, 'mira'));
  await tab(page, 'Places').click();
  await page.getByRole('button', {name: /^The Flat/u}).click();
  await expect(
    page.getByRole('heading', {name: 'The Flat', exact: true}),
  ).toBeVisible();
  await expect(remove).toHaveCount(0);

  await page.getByRole('button', {name: 'Back to Places'}).click();
  await page.getByRole('button', {name: /^The Shed/u}).click();
  await remove.click();
  await expect(sheet.locator('.world-goes')).toHaveText(
    'The thing in it goes with it.',
  );
  await sheet.getByRole('button', {name: 'Cancel'}).click();
  await expect(sheet).toHaveCount(0);
  await remove.click();
  await sheet.getByRole('button', {name: 'Remove', exact: true}).click();
  await expect(sheet).toHaveCount(0);
  await expect(
    page.getByRole('heading', {name: 'Places', exact: true}),
  ).toBeVisible();
  await expect(page.locator('.world-place-name')).toHaveText([
    'The Flat',
    'The Studio',
    'The Bakery',
  ]);

  await tab(page, 'Now').click();
  await expect(linesUnder(page, 'Lately')).toHaveText([
    'You: Removed The Shed',
    'Mira: Went to The Flat',
    'Mira: Made Rake',
    'Mira: Went to The Shed',
  ]);
});

test("page.world-both-forms: for a character who speaks another language than the person, her world's window reads in theirs: the head of a place's page and of a thing's card each give its name with her own words under it, marked with her language, and a note the person left gives what they wrote with hers under it", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(minatoHome(model));
  const head = page.locator('.world-place-top');

  model.answer(
    completion(JSON.stringify(['ハチミツの瓶', 'トーストにどうぞ。'])),
    inEnglish,
  );
  await wireOf(daemon).leaveThing('kana', {
    name: 'A jar of honey',
    kind: 'food',
    place: 'heya',
    note: 'For your toast.',
  });
  await page.goto(worldOf(daemon, 'kana'));
  await expect(page).toHaveTitle('The Harbour Town');
  await tab(page, 'Places').click();
  await page.getByRole('button', {name: /^Her Room/u}).click();
  await expect(head.getByRole('heading', {name: 'Her Room'})).toBeVisible();
  await expect(head.locator('[lang="ja"]')).toHaveText(['部屋']);
  expect(await above(head.getByRole('heading'), head.locator('[lang]'))).toBe(
    true,
  );
  // A row gives the person's form alone.
  await expect(
    page.getByRole('button', {name: 'A jar of honey Not seen yet'}),
  ).toBeVisible();
  await expect(page.locator('.ui-row [lang]')).toHaveCount(0);

  for (const [name, hers] of [
    ['Bed', ['ベッド']],
    ['A jar of honey Not seen yet', ['ハチミツの瓶', 'トーストにどうぞ。']],
  ] as const) {
    await page.getByRole('button', {name}).click();

    const card = page.getByRole('dialog');

    await expect(card.locator('[lang="ja"]')).toHaveText(hers);
    expect(
      await above(card.getByRole('heading'), card.locator('.world-hers')),
    ).toBe(true);
    await card.getByRole('button', {name: 'Close'}).click();
  }

  await page.getByRole('button', {name: 'A jar of honey Not seen yet'}).click();
  await expect(page.locator('.world-note p')).toHaveText([
    'For your toast.',
    'トーストにどうぞ。',
  ]);
  expect(
    await above(
      page.locator('.world-note p').first(),
      page.locator('.world-note-hers'),
    ),
  ).toBe(true);
});

test("page.world-not-translated: what could not be put into her language is not left, which the sheet for leaving something says in the daemon's sentence, keeping what was typed; its boxes take no more than a name and a note may hold", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(minatoHome(model));
  const sheet = page.getByRole('dialog', {name: 'Leave Something'});
  const name = sheet.getByRole('textbox', {name: 'What it is'});
  const note = sheet.getByRole('textbox', {name: 'A note with it'});

  model.answer(inEnglish, {
    status: 400,
    body: {error: {message: 'No translations today.'}},
  });
  await page.goto(worldOf(daemon, 'kana'));
  await expect(page).toHaveTitle('The Harbour Town');
  await page.getByRole('button', {name: 'Leave Something'}).click();
  await expect(name).toHaveAttribute('maxlength', '128');
  await expect(note).toHaveAttribute('maxlength', '280');
  await name.fill('Tulips');
  await note.fill('For the window.');
  await sheet.getByRole('button', {name: 'Leave It in Her Room'}).click();
  await expect(sheet.getByRole('alert')).toHaveText(
    'It was not left, because it could not be put into her language: NVIDIA provider error: No translations today.',
  );
  await expect(name).toHaveValue('Tulips');
  await expect(note).toHaveValue('For the window.');
});

test('page.world-journal: the journal says what happened by day, newest first: who did it, what, and the name it was about', async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(portHome(model));
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');

  model.answer(
    calling(['world_go', {place: 'studio'}]),
    calling(['world_make', {name: 'Paper boat', kind: 'gift'}]),
    calling(['world_use', {thing: 'Proofs'}]),
    reply('At the studio.'),
  );
  await say('What are you up to?', 'up');
  await wire.leaveThing('mira', {
    name: 'A jar of honey',
    kind: 'food',
    place: 'flat',
  });
  await page.goto(worldOf(daemon, 'mira'));
  await tab(page, 'Journal').click();
  await expect(linesUnder(page, 'Today')).toHaveText([
    'You: Left A jar of honey',
    'Mira: Used Proofs',
    'Mira: Made Paper boat',
    'Mira: Went to The Studio',
  ]);
});

test('page.world-kept: a line of the journal her world keeper wrote from her words says From her words after what it says, and a line of her own does not', async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({
        project02: {...model.settings, keeperProvider: 'nvidia'},
      }),
      'character-data': {
        mira: {'config.json': configJson({project02: {heartbeat: 'off'}})},
      },
    }),
  );
  const say = await converse(wireOf(daemon), 'mira');
  const today = page
    .locator('.ui-section')
    .filter({has: page.getByRole('heading', {name: 'Today', exact: true})})
    .locator('.ui-row');

  model.answer(
    calling(['world_go', {place: 'studio'}]),
    reply('At the studio.'),
    reply('Making tea.'),
    completion(JSON.stringify([{do: 'make', name: 'Tea', kind: 'drink'}])),
  );
  await say('Where are you?', 'where');
  await say('What are you up to?', 'up');
  await page.goto(worldOf(daemon, 'mira'));
  await tab(page, 'Journal').click();
  await expect(linesUnder(page, 'Today')).toHaveText([
    'Mira: Made Tea',
    'Mira: Went to The Studio',
  ]);
  await expect(today.filter({hasText: 'From her words'})).toHaveText([
    /Mira: Made Tea\s*From her words/u,
  ]);
});

test('page.world-shared: with two living in one world, her page says whom she lives with; the person leaves a thing for one of them, which its row and its card say; and the journal narrows to the lines of one of them, or of the person', async ({
  page,
}) => {
  const model = await startModelServer();
  const quiet = {'config.json': configJson({project02: {heartbeat: 'off'}})};
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({project02: model.settings}),
      characters: {
        juno: {
          'project02.character.json': characterJson('juno', 'Juno', {
            world: 'the-port',
          }),
        },
      },
      'character-data': {mira: quiet, juno: quiet},
    }),
  );
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const sheet = page.getByRole('dialog', {name: 'Leave Something'});
  const left = page.getByRole('button', {
    name: 'A jar of honey Not seen yet For Juno',
  });
  const card = page.getByRole('dialog', {name: 'A jar of honey'});
  const whose = page.getByRole('group', {name: 'Whose'});

  model.answer(calling(['world_go', {place: 'studio'}]), reply('Off to work.'));
  await say('Where are you off to?', 'where');

  await page.goto(daemon.url);
  await page.getByRole('button', {name: 'Settings for Mira'}).click();
  await expect(
    page
      .locator('.group')
      .filter({has: page.getByRole('heading', {name: 'World', exact: true})})
      .locator('.lives-with')
      .getByText('Juno', {exact: true}),
  ).toBeVisible();

  await page.goto(worldOf(daemon, 'mira'));
  await page.getByRole('button', {name: 'Leave Something'}).click();
  await expect(sheet.getByRole('button', {name: 'Anyone'})).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await sheet.getByRole('textbox', {name: 'What it is'}).fill('A jar of honey');
  await sheet
    .getByRole('group', {name: 'For'})
    .getByRole('button', {name: 'Juno'})
    .click();
  await sheet.getByRole('button', {name: /^Leave It in/u}).click();
  await expect(sheet).toHaveCount(0);
  await left.click();
  await expect(card.locator('.world-fact')).toHaveText([
    'WhereThe Studio',
    /^Left byYou, \d/u,
    'ForJuno',
    'Seen by MiraNot yet',
  ]);
  await card.getByRole('button', {name: 'Close'}).click();

  await tab(page, 'Journal').click();
  await expect(whose.getByRole('button')).toHaveText([
    'All',
    'Juno',
    'Mira',
    'You',
  ]);
  await expect(linesUnder(page, 'Today')).toHaveText([
    'You: Left A jar of honey',
    'Mira: Went to The Studio',
  ]);
  await whose.getByRole('button', {name: 'Mira'}).click();
  await expect(whose.getByRole('button', {name: 'Mira'})).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(linesUnder(page, 'Today')).toHaveText([
    'Mira: Went to The Studio',
  ]);
  await whose.getByRole('button', {name: 'You'}).click();
  await expect(linesUnder(page, 'Today')).toHaveText([
    'You: Left A jar of honey',
  ]);
});

test("page.world-plugin-thing: a thing a plugin of her world left says so on its card, by the plugin's name and when, and the journal says the plugin left it", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(hollowHome(model));

  await page.goto(worldOf(daemon, 'ada'));
  await expect(linesUnder(page, 'Lately')).toHaveText(['Fishing left Trout']);
  await page.getByRole('button', {name: 'The Lake'}).click();
  await page.getByRole('button', {name: 'Trout'}).click();
  await expect(
    page.getByRole('dialog', {name: 'Trout'}).locator('.world-fact'),
  ).toHaveText(['WhereThe Lake', /^Left byFishing, \d/u, 'Enough For1 time']);
});
