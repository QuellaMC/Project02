import {expect, type Locator, type Page} from '@playwright/test';

import {
  asker,
  fileOf,
  publish,
  quiet,
  reminders,
  sampler,
} from '../conformance/harness/apps.ts';
import {startCatalogServer} from '../conformance/harness/catalog-server.ts';
import {startDaemon, type Daemon} from '../conformance/harness/daemon.ts';
import {
  characterJson,
  configJson,
  createHome,
  worldJson,
} from '../conformance/harness/home.ts';
import {
  calling,
  reply,
  startModelServer,
  type ModelServer,
} from '../conformance/harness/model-server.ts';
import {respondedWhole, saying} from '../conformance/harness/responses.ts';
import {
  conversationOf,
  converse,
  saveConfig,
  sender,
  wireOf,
} from '../conformance/harness/wire.ts';
import {test} from './fixture.ts';

// A ring's time is drawn on the person's clock, in their language and zone:
// here American English and UTC, so the time an alarm was set for reads as
// the test names it.
test.use({locale: 'en-US', timezoneId: 'UTC'});

/** Her phone's address on the daemon: the page's own, naming her, the token in its fragment. */
function phoneOf(daemon: Daemon, characterId: string): string {
  return `${daemon.origin}/?phone=${encodeURIComponent(characterId)}#token=${daemon.token}`;
}

/** A home where Mira answers through `model`, the person goes by Sam and her heartbeat is off; her Clock keeps `clock`, when the test gives it one. */
function quietHome(model: ModelServer, clock?: object): string {
  return createHome({
    'config.json': configJson({
      project02: {...model.settings, userDisplayName: 'Sam'},
    }),
    'character-data': {
      mira: {
        'config.json': configJson({project02: {heartbeat: 'off'}}),
        ...(clock === undefined
          ? {}
          : {
              'plugin-data': {
                phone: {apps: {'clock.json': JSON.stringify(clock)}},
              },
            }),
      },
    },
  });
}

/** A home of Mira's and Nova's, both answering through `model`, their heartbeats off. */
function twoHome(model: ModelServer): string {
  const quiet = {'config.json': configJson({project02: {heartbeat: 'off'}})};

  return createHome({
    'config.json': configJson({project02: model.settings}),
    characters: {
      nova: {'project02.character.json': characterJson('nova', 'Nova')},
    },
    'character-data': {mira: quiet, nova: quiet},
  });
}

/** Mira's phone switched off or on in her settings, as her settings page switches a plugin. */
async function switchPhone(daemon: Daemon, enabled: boolean): Promise<void> {
  await saveConfig(
    wireOf(daemon),
    {scope: 'character', characterId: 'mira'},
    {kind: 'section_enabled', namespace: 'plugins', id: 'phone', enabled},
  );
}

/** Her home screen's Clock, which a tab named World Clock is not. */
function clockIcon(page: Page) {
  return page.getByRole('button', {name: 'Clock', exact: true});
}

/** The chat's Her Phone button, for the character whose chat is on screen. */
function herPhoneButton(page: Page) {
  return page.getByRole('button', {name: /^Her Phone/u});
}

/** Within half a pixel: where boxes meet. */
const near = 0.5;

type Box = NonNullable<Awaited<ReturnType<Locator['boundingBox']>>>;

/** Where `locator` is drawn. */
async function boxOf(locator: Locator): Promise<Box> {
  const box = await locator.boundingBox();

  if (box === null) {
    throw new Error(`${String(locator)} is not drawn`);
  }

  return box;
}

/** Where each of what `locator` finds is drawn, in order. */
async function boxesOf(locator: Locator): Promise<Box[]> {
  return Promise.all((await locator.all()).map(boxOf));
}

/** Whether `lower` starts where `upper` ends, or below it. */
function under(upper: Box, lower: Box): boolean {
  return lower.y + near >= upper.y + upper.height;
}

/** Whether `inner` lies whole within `outer`, nothing of it cut off. */
function holds(outer: Box, inner: Box): boolean {
  return (
    inner.x + near >= outer.x &&
    inner.y + near >= outer.y &&
    inner.x + inner.width <= outer.x + outer.width + near &&
    inner.y + inner.height <= outer.y + outer.height + near
  );
}

/** Whether `right` starts where `left` ends, or after it, on the same line. */
function beside(left: Box, right: Box): boolean {
  return (
    Math.abs(left.y - right.y) <= near && right.x + near >= left.x + left.width
  );
}

/** Whether each box of `boxes` stands to the one after it as `placed` says. */
function inTurn(
  boxes: readonly Box[],
  placed: (box: Box, next: Box) => boolean,
): boolean {
  return boxes.every((box, at) => {
    const next = boxes[at + 1];

    return next === undefined || placed(box, next);
  });
}

/** The colour the page's `token` paints, as a drawn colour reads. */
async function colourOf(page: Page, token: string): Promise<string> {
  return page.evaluate<string>(`(() => {
    const probe = document.body.appendChild(document.createElement('span'));
    probe.style.color = 'var(${token})';
    const colour = getComputedStyle(probe).color;
    probe.remove();
    return colour;
  })()`);
}

/** A line to Mira, sent from her chat. */
async function tellMira(page: Page, line: string): Promise<void> {
  const composer = page.getByRole('textbox', {name: 'Message Mira'});

  await composer.fill(line);
  await composer.press('Enter');
}

async function chatWith(page: Page, name: string): Promise<void> {
  await page
    .getByRole('complementary', {name: 'Chats'})
    .getByRole('button', {name: new RegExp(`^${name}\\b`, 'u')})
    .click();
  await expect(
    page.getByRole('textbox', {name: `Message ${name}`}),
  ).toBeVisible();
}

test("page.phone-follows-her: her phone's address shows her home screen with the Clock; she sets an alarm and the window goes to the Alarms view with the alarm on it and says what she did; the person opens another view and her home screen, and what she has in front is untouched; her settings switching her phone off is said where her phone was, and on again brings it back; an address naming nobody says so where her phone would be", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(quietHome(model));
  const wire = wireOf(daemon);
  const line = page.locator('.phone-line');

  await page.goto(phoneOf(daemon, 'mira'));
  await expect(page).toHaveTitle("Mira's Phone");
  await expect(page.getByText('Watching')).toBeVisible();
  await expect(clockIcon(page)).toBeVisible();
  await expect(line).toHaveText('Nothing open');

  const say = await converse(wire, 'mira');

  model.answer(
    calling(['phone_open', {app: 'clock'}]),
    calling([
      'phone_use',
      {
        app: 'clock',
        action: 'set_alarm',
        input: {hour: 7, minute: 0, label: 'Wake Sam'},
      },
    ]),
    reply('Set for seven.'),
  );
  await say('Wake me at seven.', 'wake');
  await expect(page.getByRole('heading', {name: 'Alarms'})).toBeVisible();
  await expect(page.locator('.ui-row')).toContainText('7:00 AMWake Sam');
  await expect(page.getByRole('img', {name: 'On'})).toBeVisible();
  await expect(line).toContainText('Set an alarm');

  await page.getByRole('button', {name: 'World Clock'}).click();
  await expect(page.getByRole('heading', {name: 'World Clock'})).toBeVisible();
  await expect(page.getByText('No World Clocks')).toBeVisible();
  await page.getByRole('button', {name: 'Home'}).click();
  await expect(clockIcon(page)).toBeVisible();
  expect(await wire.phone('mira')).toMatchObject({
    status: 'ok',
    front: {appId: 'clock', viewId: 'alarms'},
    did: {words: 'Set an alarm'},
  });

  await switchPhone(daemon, false);
  await expect(page.locator('.phone-said')).toHaveText(
    'Mira has no phone: her settings switch it off.',
  );
  await switchPhone(daemon, true);
  await expect(clockIcon(page)).toBeVisible();

  await page.goto(phoneOf(daemon, 'nova'));
  await expect(page.locator('.phone-said')).toHaveText(
    'Character "nova" was not found; the characters are mira, wren.',
  );
});

test("page.phone-rings: while a moment of hers that a ring began runs, her phone's window shows it ringing, with the ring's title, the time it was set for and its body, and says so under it; once the moment ends, her phone again", async ({
  page,
}) => {
  const model = await startModelServer();
  // Her Clock holds alarm a1, Wake Sam at 07:00 once, its ring long gone:
  // it rings at her start, in a moment of her own whose answer is held.
  const asked = model.hold();
  const daemon = await startDaemon(
    quietHome(model, {
      storage: {
        issued: {a: 1},
        alarms: [
          {id: 'a1', hour: 7, minute: 0, label: 'Wake Sam', days: [], on: true},
        ],
      },
      rings: [
        {
          id: 'a1',
          at: '2026-01-05T07:00:00.000Z',
          title: 'Alarm',
          body: 'Wake Sam',
        },
      ],
    }),
  );
  const ringing = page.locator('.phone-ringing');

  await asked.arrived();
  await page.goto(phoneOf(daemon, 'mira'));
  await expect(ringing.locator('.phone-ringing-title')).toHaveText('Alarm');
  await expect(ringing.locator('.phone-ringing-time')).toHaveText('7:00');
  await expect(ringing.locator('.phone-ringing-body')).toHaveText('Wake Sam');
  await expect(ringing).toContainText('Ringing');
  await expect(page.locator('.phone-line')).toContainText(
    'Her phone is ringing',
  );

  asked.release(reply('Up you get, Sam.'));
  await expect(ringing).toHaveCount(0);
  await expect(clockIcon(page)).toBeVisible();
});

test('page.phone-view-end: a view of an app whose views are tabs, longer than her screen, scrolled to its end shows its last row above the tabs, not under them', async ({
  page,
}) => {
  const model = await startModelServer();
  // Her Clock holds twelve alarms, all off: more than her screen shows.
  const daemon = await startDaemon(
    quietHome(model, {
      storage: {
        issued: {a: 12},
        alarms: Array.from({length: 12}, (_, at) => ({
          id: `a${String(at + 1)}`,
          hour: 6 + at,
          minute: 0,
          label: `Alarm ${String(at + 1)}`,
          days: [],
          on: false,
        })),
      },
    }),
  );
  const rows = page.locator('.ui-row');

  await page.goto(phoneOf(daemon, 'mira'));
  await clockIcon(page).click();
  await expect(rows).toHaveCount(12);

  const runsPast = await page.evaluate<boolean>(`(() => {
    const view = document.querySelector('.phone-pieces');
    view.scrollTop = view.scrollHeight;
    return view.scrollHeight > view.clientHeight;
  })()`);
  const [last, tabs] = await Promise.all([
    boxOf(rows.last()),
    boxOf(page.getByRole('navigation', {name: 'Clock'})),
  ]);

  expect({runsPast, lastAboveTabs: under(last, tabs)}).toEqual({
    runsPast: true,
    lastAboveTabs: true,
  });
});

test('page.phone-sleep: while her Clock keeps her sleep times, its Alarms view draws them on a card under Sleep, Wind Down and Wake Up side by side with a hairline between, each its tile beside its name, on indigo and on orange, and its time under them; her alarms stand under Other, below it', async ({
  page,
}) => {
  const model = await startModelServer();
  // Her Clock keeps her sleep times, 10:30 PM and 7:00 AM, and alarm a1,
  // Yoga at 6:30 AM on weekdays, switched off.
  const daemon = await startDaemon(
    quietHome(model, {
      storage: {
        issued: {a: 1},
        sleep: {
          windDown: {hour: 22, minute: 30},
          wakeUp: {hour: 7, minute: 0},
        },
        alarms: [
          {
            id: 'a1',
            hour: 6,
            minute: 30,
            label: 'Yoga',
            days: [1, 2, 3, 4, 5],
            on: false,
          },
        ],
      },
    }),
  );
  const halves = page.locator('.phone-time');
  const tiles = halves.locator('.tile');

  await page.goto(phoneOf(daemon, 'mira'));
  await clockIcon(page).click();
  await expect(page.locator('.ui-head')).toHaveText(['Sleep', 'Other']);
  await expect(halves).toHaveText(['Wind Down10:30 PM', 'Wake Up7:00 AM']);
  await expect(page.locator('.ui-row')).toHaveText(['6:30 AMYoga, weekdays']);

  const [card, other, alarms, drawn, drawnTiles, names, readings] =
    await Promise.all([
      boxOf(page.locator('.phone-times')),
      boxOf(page.getByRole('heading', {name: 'Other'})),
      boxOf(page.locator('.ui-row')),
      boxesOf(halves),
      boxesOf(tiles),
      boxesOf(page.locator('.phone-time-name')),
      boxesOf(page.locator('.phone-time-reading')),
    ]);

  expect({
    halvesSideBySide: inTurn(drawn, beside),
    halvesWhole: drawn.every(half => holds(card, half)),
    tilesStartNames: drawnTiles.every((tile, at) => {
      const name = names[at];

      return (
        name !== undefined &&
        holds(name, tile) &&
        Math.abs(tile.x - name.x) <= near
      );
    }),
    timesUnderNames: names.every((name, at) => {
      const reading = readings[at];

      return reading !== undefined && under(name, reading);
    }),
    otherUnderCard: under(card, other),
    alarmsUnderOther: under(other, alarms),
  }).toEqual({
    halvesSideBySide: true,
    halvesWhole: true,
    tilesStartNames: true,
    timesUnderNames: true,
    otherUnderCard: true,
    alarmsUnderOther: true,
  });
  await expect(halves.last()).toHaveCSS(
    'box-shadow',
    `${await colourOf(page, '--divider')} 1px 0px 0px 0px inset`,
  );
  await expect(tiles.first()).toHaveCSS('background-color', 'rgb(86, 74, 222)');
  await expect(tiles.last()).toHaveCSS('background-color', 'rgb(197, 83, 0)');
});

test("page.phone-calendar: her phone's Calendar, on its red tile, draws the month of her world as the design does: its name the title with the year after it, quieter; the weekdays' letters, Monday first, over its days laid into weeks from the Wednesday it begins on; today on the red disc; a dot under each day that holds something and under no other; and under Coming Up what those days hold, one line each with its day", async ({
  page,
}) => {
  const model = await startModelServer();
  // Juno lives in The Isle, whose first day was Tuesday 7 April 212: today
  // there is within three days of it, and her Calendar keeps what the 11th
  // and the 15th hold, after any today it can be.
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({project02: model.settings}),
      characters: {
        juno: {
          'project02.character.json': characterJson('juno', 'Juno', {
            world: 'the-isle',
          }),
        },
      },
      worlds: {
        'the-isle': {
          'project02.world.json': worldJson({
            id: 'the-isle',
            name: 'The Isle',
            begins: {month: 4, day: 7, year: 212},
            places: [{id: 'shore', name: 'The Shore'}],
          }),
        },
      },
      'character-data': {
        juno: {
          'config.json': configJson({project02: {heartbeat: 'off'}}),
          'plugin-data': {
            phone: {
              apps: {
                'calendar.json': JSON.stringify({
                  storage: {
                    issued: 2,
                    events: [
                      {
                        id: 'e1',
                        title: 'Mr. Osk inspects',
                        year: 212,
                        month: 4,
                        day: 15,
                      },
                      {
                        id: 'e2',
                        title: 'Hill round',
                        year: 212,
                        month: 4,
                        day: 11,
                      },
                    ],
                  },
                }),
              },
            },
          },
        },
      },
    }),
  );
  const {screen} = (await wireOf(daemon).phoneScreen(
    'juno',
    'calendar',
    'calendar',
  )) as {
    readonly screen: {readonly items: readonly [{readonly today: number}]};
  };
  const [{today}] = screen.items;
  const calendar = page.getByRole('button', {name: 'Calendar', exact: true});
  const heads = page.locator('.phone-month-head');
  const days = page.locator('.phone-month-day');
  const marked = days.filter({has: page.locator('.phone-month-dot')});
  const disc = page.locator('[aria-current="date"] .phone-month-number');

  await page.goto(phoneOf(daemon, 'juno'));
  await expect(calendar.locator('.tile')).toHaveCSS(
    'background-color',
    'rgb(215, 0, 21)',
  );
  await calendar.click();
  await expect(page.getByRole('heading', {name: 'April 212'})).toBeVisible();
  await expect(page.locator('.phone-month-year')).toHaveCSS(
    'font-weight',
    '400',
  );
  await expect(heads).toHaveText(['M', 'T', 'W', 'T', 'F', 'S', 'S']);
  await expect(days).toHaveText(
    Array.from({length: 30}, (_, at) => String(at + 1)),
  );
  await expect(disc).toHaveText(String(today));
  await expect(disc).toHaveCSS(
    'background-color',
    await colourOf(page, '--red'),
  );
  await expect(marked).toHaveText(['11', '15']);
  await expect(page.locator('.ui-head')).toHaveText(['Today', 'Coming Up']);
  await expect(page.locator('.phone-text')).toHaveText('No Events');
  await expect(page.locator('.ui-row')).toHaveText([
    'Hill roundSat, Apr 11',
    'Mr. Osk inspectsWed, Apr 15',
  ]);

  const [columns, drawn, numbers, dots, rows] = await Promise.all([
    boxesOf(heads),
    boxesOf(days),
    boxesOf(marked.locator('.phone-month-number')),
    boxesOf(page.locator('.phone-month-dot')),
    boxesOf(page.locator('.ui-row')),
  ]);
  const first = drawn[0];

  expect({
    // The 1st is under W, and each day after it the next of the week, a
    // Monday starting the next week.
    inWeeks: drawn.every((day, at) => {
      const cell = 2 + at;
      const column = columns[cell % 7];

      return (
        first !== undefined &&
        column !== undefined &&
        Math.abs(day.x - column.x) <= near &&
        Math.abs(day.y - (first.y + Math.floor(cell / 7) * first.height)) <=
          near
      );
    }),
    dotsUnderTheirDays: dots.every((dot, at) => {
      const number = numbers[at];

      return (
        number !== undefined &&
        under(number, dot) &&
        Math.abs(dot.x + dot.width / 2 - (number.x + number.width / 2)) <= near
      );
    }),
    // A row of one line stands at a row's least height, 46.
    rowsOneLine: rows.every(row => row.height <= 46 + near),
  }).toEqual({inWeeks: true, dotsUnderTheirDays: true, rowsOneLine: true});
});

test("page.phone-button: her chat's Her Phone button opens her phone's address in a window and is pressed while that window shows her phone, a browser's popup with no pin; closing the window, or clicking the button again, leaves it plain; with her phone open, another character's takes the same window; a browser that blocks the window is told what to allow; once her settings switch her phone off, her chat has no button", async ({
  context,
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(twoHome(model));
  const button = herPhoneButton(page);

  await page.goto(daemon.url);
  await chatWith(page, 'Mira');
  await expect(button).toHaveAttribute('aria-pressed', 'false');

  const [phone] = await Promise.all([
    page.waitForEvent('popup'),
    button.click(),
  ]);

  await expect(phone).toHaveURL(phoneOf(daemon, 'mira'));
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await expect(
    phone.getByRole('button', {name: 'Keep on top of other windows'}),
  ).toHaveCount(0);
  await Promise.all([
    phone.waitForEvent('close'),
    // The click closes the very window it is made in, which may be gone
    // before the click is said to have landed: only then is that no failure.
    phone
      .getByRole('button', {name: 'Close her phone'})
      .click()
      .catch((error: unknown) => {
        if (!phone.isClosed()) {
          throw error;
        }
      }),
  ]);
  await expect(button).toHaveAttribute('aria-pressed', 'false');

  const [again] = await Promise.all([
    page.waitForEvent('popup'),
    button.click(),
  ]);

  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await Promise.all([again.waitForEvent('close'), button.click()]);
  await expect(button).toHaveAttribute('aria-pressed', 'false');

  const [shared] = await Promise.all([
    page.waitForEvent('popup'),
    button.click(),
  ]);

  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await chatWith(page, 'Nova');
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  await button.click();
  await expect(shared).toHaveURL(phoneOf(daemon, 'nova'));
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  expect(context.pages()).toEqual([page, shared]);
  await chatWith(page, 'Mira');
  await expect(button).toHaveAttribute('aria-pressed', 'false');

  // A browser that blocks the window answers its opening with nothing.
  await page.evaluate('void (window.open = () => null)');
  await button.click();
  await expect(page.locator('main > .notice')).toHaveText([
    "This browser blocked her phone's window. Allow pop-ups for this page, then click Her Phone again.",
  ]);

  await switchPhone(daemon, false);
  await expect(button).toHaveCount(0);
});

test("page.phone-in-use: while a turn of hers that called a tool of her phone waits for her reply, her chat's Her Phone button carries a dot and the thread says she is using her phone, her phone's window closed; once the turn ends, both are gone", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(quietHome(model));
  const using = page.getByText('Mira is using her phone…');
  const dot = herPhoneButton(page).getByRole('img', {name: 'In use'});

  await page.goto(daemon.url);
  await expect(herPhoneButton(page)).toBeVisible();
  model.answer(calling(['phone_open', {app: 'clock'}]));

  const asked = model.hold();

  await tellMira(page, 'Is my alarm on?');
  await asked.arrived();
  await expect(using).toBeVisible();
  await expect(dot).toBeVisible();

  asked.release(reply('No alarm yet.'));
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'No alarm yet.',
  ]);
  await expect(using).toHaveCount(0);
  await expect(dot).toHaveCount(0);
});

test("page.store-app-approved: her phone's window shows the App Store's list as she opens it, each app with its name, its summary and how it stands on her phone, then the page of the app she looks at; once she asks to install it the page says it waits for the person while her chat's card says in a sentence what she wants; Allow takes the card away, the page says Installed, and the app is on her home screen", async ({
  context,
  page,
}) => {
  const model = await startModelServer();
  const catalog = await startCatalogServer();

  publish(catalog, [reminders], [quiet('notes', 'Notes', '1.0.0')]);

  const daemon = await startDaemon(quietHome(model), catalog.env);
  const phone = await context.newPage();
  const card = page.getByRole('group', {
    name: 'Mira wants to install Reminders',
  });
  const pill = phone.locator('.phone-app-header .ui-badge');

  expect(await wireOf(daemon).installApp('mira', 'notes')).toMatchObject({
    status: 'ok',
  });
  await phone.goto(phoneOf(daemon, 'mira'));
  await page.goto(daemon.url);
  model.answer(calling(['phone_open', {app: 'store'}]));

  const looking = model.hold();

  await tellMira(page, 'Is there an app for reminders?');
  await looking.arrived();
  await expect(phone.getByRole('heading', {name: 'App Store'})).toBeVisible();
  await expect(phone.locator('.ui-row')).toHaveText([
    'RemindersThings to do, on a day and time',
    'NotesNotes, quietlyInstalled',
  ]);

  const asking = model.hold();

  looking.release(
    calling([
      'phone_use',
      {app: 'store', action: 'show_app', input: {app: 'reminders'}},
    ]),
  );
  await asking.arrived();
  await expect(
    phone.getByRole('heading', {name: 'Reminders', exact: true}),
  ).toBeVisible();
  await expect(pill).toHaveText('Not on her phone');
  // The app's page is another page of the store's view, not rows it gained.
  await expect(phone.locator('.phone-row-new')).toHaveCount(0);

  model.answer(reply('It is on my phone now.'));
  asking.release(calling(['phone_install', {app: 'reminders'}]));
  await expect(pill).toHaveText('Waiting for you');
  await expect(card).toHaveAccessibleDescription(
    'From the App Store. It keeps its own data and can wake her up.',
  );

  await card.getByRole('button', {name: 'Allow', exact: true}).click();
  await expect(card).toHaveCount(0);
  await expect(pill).toHaveText('Installed');
  await phone.getByRole('button', {name: 'Home'}).click();
  await expect(
    phone.getByRole('button', {name: 'Reminders', exact: true}),
  ).toBeVisible();
});

test("page.store-app-denied: while her ask to install an app on the App Store's list waits for the person, the app's row says Waiting and her chat's card what she wants; Don't Allow takes the card away, she answers, and the row says nothing of the app being on her phone", async ({
  context,
  page,
}) => {
  const model = await startModelServer();
  const catalog = await startCatalogServer();

  publish(catalog, [reminders]);

  const daemon = await startDaemon(quietHome(model), catalog.env);
  const phone = await context.newPage();
  const card = page.getByRole('group', {
    name: 'Mira wants to install Reminders',
  });
  const row = phone.locator('.ui-row');

  await phone.goto(phoneOf(daemon, 'mira'));
  await page.goto(daemon.url);
  model.answer(
    calling(['phone_open', {app: 'store'}]),
    calling(['phone_install', {app: 'reminders'}]),
    reply('Maybe later, then.'),
  );
  await tellMira(page, 'Get the reminders app.');
  await expect(row).toHaveText(
    'RemindersThings to do, on a day and timeWaiting',
  );
  await expect(card).toBeVisible();

  await card.getByRole('button', {name: "Don't Allow"}).click();
  await expect(card).toHaveCount(0);
  await expect(page.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Maybe later, then.',
  ]);
  await expect(row).toHaveText('RemindersThings to do, on a day and time');
});

test("page.phone-pieces: an app's view draws each piece where the design puts it: a glance's title, reading, caption and detail one under another; a strip's cells side by side, whole on its card, each a label over its value; each range whole on its card, its bar on one track the rows share, between its low and its high, as far in and as wide as its numbers say; a note under what it follows; a field's words; and a row's title in the link's colour, with no link to follow; a glance at the head of a screen stands where the view's title would", async ({
  page,
}) => {
  const model = await startModelServer();
  const catalog = await startCatalogServer();

  publish(catalog, [sampler]);

  const daemon = await startDaemon(quietHome(model), catalog.env);
  const glance = page.locator('.phone-glance > *');
  const cells = page.locator('.phone-cell');
  const title = page.getByText('Green tea brewing guide');

  expect(await wireOf(daemon).installApp('mira', 'sampler')).toMatchObject({
    status: 'ok',
  });
  await page.goto(phoneOf(daemon, 'mira'));
  await page.getByRole('button', {name: 'Sampler', exact: true}).click();
  await expect(glance).toHaveText([
    'Seattle',
    '12°',
    'Light Rain',
    'H: 14° L: 8°',
  ]);
  await expect(page.getByRole('heading', {level: 2})).toHaveText(['Seattle']);
  await expect(cells).toHaveText([
    'Now12°',
    '10AM12°',
    '11AM13°',
    '12PM14°',
    '1PM14°',
    '2PM13°',
  ]);
  await expect(page.locator('.phone-range')).toHaveText([
    'Wed8°14°',
    'Thu7°12°',
    'Sat5°10°',
  ]);
  await expect(page.locator('.ui-foot')).toHaveText(
    'Weather data by Open-Meteo.com',
  );
  await expect(page.locator('.phone-field')).toHaveText(
    'how long to steep green tea',
  );

  const [lines, drawnCells, labels, values, rows, lows, tracks, bars, highs] =
    await Promise.all([
      boxesOf(glance),
      boxesOf(cells),
      boxesOf(page.locator('.phone-cell-label')),
      boxesOf(page.locator('.phone-cell-value')),
      boxesOf(page.locator('.phone-range')),
      boxesOf(page.locator('.phone-range-low')),
      boxesOf(page.locator('.phone-range-track')),
      boxesOf(page.locator('.phone-range-bar')),
      boxesOf(page.locator('.phone-range-high')),
    ]);
  const [strip, ranges, track, note] = await Promise.all([
    boxOf(page.locator('.phone-strip')),
    boxOf(page.locator('.phone-ranges')),
    boxOf(page.locator('.phone-range-track').first()),
    boxOf(page.locator('.ui-foot')),
  ]);
  const onTrack = (at: number): number =>
    Math.round(((at - track.x) / track.width) * 100);

  expect({
    glanceStacked: inTurn(lines, under),
    cellsSideBySide: inTurn(drawnCells, beside),
    labelsOverValues: labels.every((label, at) => {
      const value = values[at];

      return value !== undefined && under(label, value);
    }),
    cellsWhole: drawnCells.every(cell => holds(strip, cell)),
    rowsWhole: rows.every(row => holds(ranges, row)),
    oneTrack: tracks.every(
      each =>
        Math.abs(each.x - track.x) <= near &&
        Math.abs(each.width - track.width) <= near,
    ),
    lowsBefore: lows.every(low => low.x + low.width <= track.x + near),
    highsAfter: highs.every(high => high.x + near >= track.x + track.width),
    noteUnderRanges: under(ranges, note),
  }).toEqual({
    glanceStacked: true,
    cellsSideBySide: true,
    labelsOverValues: true,
    cellsWhole: true,
    rowsWhole: true,
    oneTrack: true,
    lowsBefore: true,
    highsAfter: true,
    noteUnderRanges: true,
  });
  expect(bars.map(bar => [onTrack(bar.x), onTrack(bar.x + bar.width)])).toEqual(
    [
      [33, 100],
      [22, 78],
      [0, 56],
    ],
  );

  await expect(title).toHaveCSS('color', await colourOf(page, '--link'));
  await expect(page.getByRole('link')).toHaveCount(0);
});

test("page.phone-bubbles: her phone's window draws a conversation as bubbles, hers at the line's end in the accent colour and the other's at its start on a card, and shows its end as a chat does: once she asks her app, signed in with Sam's OpenAI API, a question whose answer runs past the screen, the window is on its view with the answer's end in sight", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(
    createHome({
      'config.json': configJson({
        project02: {
          ...model.settings,
          userDisplayName: 'Sam',
          openaiApiKey: model.openai.settings.openaiApiKey,
        },
      }),
      'character-data': {
        mira: {'config.json': configJson({project02: {heartbeat: 'off'}})},
      },
    }),
    model.openai.env,
  );
  const wire = wireOf(daemon);
  const question = 'How do I wake someone who hates mornings?';
  const answer = Array.from(
    {length: 30},
    (_, at) => `Step ${String(at + 1)}: open the curtains a little more.`,
  ).join(' ');
  const hers = page.locator('.phone-bubble-her');
  const theirs = page.locator('.phone-bubble-them');

  await wire.addApp('mira', fileOf(asker));
  await wire.signInApp('mira', 'asker', {connection: 'openai'});
  await page.goto(phoneOf(daemon, 'mira'));
  await expect(page.getByRole('button', {name: 'Asker'})).toBeVisible();

  const say = await converse(wire, 'mira');

  model.answer(
    calling(['phone_use', {app: 'asker', action: 'ask', input: {question}}]),
    respondedWhole(saying(answer)),
    reply('Gently, it says.'),
  );
  await say('Ask Asker.', 'ask');
  await expect(page.locator('.phone-bubble')).toHaveText([question, answer]);

  const [her, them] = await Promise.all([boxOf(hers), boxOf(theirs)]);

  expect({
    herAtTheEnd: them.x + them.width + near < her.x + her.width,
    theirsAtTheStart: them.x + near < her.x,
  }).toEqual({herAtTheEnd: true, theirsAtTheStart: true});
  await expect(hers).toHaveCSS(
    'background-color',
    await colourOf(page, '--link'),
  );
  await expect(theirs).toHaveCSS(
    'background-color',
    await colourOf(page, '--card'),
  );
  expect(
    await page.evaluate<{readonly runsPast: boolean; readonly atEnd: boolean}>(
      `(() => {
        const view = document.querySelector('.phone-pieces');
        return {
          runsPast: view.scrollHeight > view.clientHeight,
          atEnd: view.scrollHeight - view.clientHeight - view.scrollTop <= 1,
        };
      })()`,
    ),
  ).toEqual({runsPast: true, atEnd: true});
});

test("page.phone-messages: in her phone's window, Messages, first on her home screen, opens the conversation as it went through Messages, Sam named at its head: her message at the line's end in the page's blue, his at its start on a card, and nothing written in Telegram; a message committed there joins it; a conversation longer than her screen scrolls on her phone, its end in sight, and the window, at the size it opens, has nothing to scroll", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(quietHome(model));
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');
  const send = await sender(wire);
  const thread = page.locator('.phone-thread');
  const said = thread.locator('.bubble-text');

  model.answer(
    reply('Hello, Sam.'),
    reply('Hello on Telegram.'),
    reply('Still here.'),
  );
  await say('Hello from the page.', 'page');
  await send({
    conversationId,
    text: 'From Telegram.',
    source: 'telegram:mira_bot',
    clientMessageId: 'telegram',
  });
  await page.goto(phoneOf(daemon, 'mira'));
  await expect(page.locator('.phone-app')).toHaveText([
    'Messages',
    'Clock',
    'Calendar',
    'App Store',
  ]);
  await page.getByRole('button', {name: 'Messages', exact: true}).click();
  await expect(said).toHaveText(['Hello from the page.', 'Hello, Sam.']);
  await expect(thread.locator('.phone-thread-name')).toHaveText('Sam');

  const hers = thread.locator('.bubble-own');
  const theirs = thread.locator('.bubble-theirs');
  const [her, them, lines] = await Promise.all([
    boxOf(hers),
    boxOf(theirs),
    boxOf(thread.locator('.lines')),
  ]);

  expect({
    herAtTheEnd: Math.abs(her.x + her.width - (lines.x + lines.width)) <= near,
    theirsAtTheStart: Math.abs(them.x - lines.x) <= near,
  }).toEqual({herAtTheEnd: true, theirsAtTheStart: true});
  await expect(hers.locator('.bubble-text')).toHaveText('Hello, Sam.');
  await expect(hers).toHaveCSS(
    'background-color',
    await colourOf(page, '--link'),
  );
  await expect(theirs).toHaveCSS(
    'background-color',
    await colourOf(page, '--card'),
  );

  await say('Are you there?', 'there');
  await expect(said).toHaveText([
    'Hello from the page.',
    'Hello, Sam.',
    'Are you there?',
    'Still here.',
  ]);

  // Her phone's window as it opens, and messages under one of hers that is
  // taller than her screen.
  await page.setViewportSize({width: 372, height: 792});
  model.answer(
    reply(
      Array.from({length: 60}, (_, at) => `Line ${String(at + 1)}.`).join('\n'),
    ),
    reply('That is all.'),
  );
  await say('Tell me all of it.', 'all');
  await say('And then?', 'then');
  await expect(said).toHaveCount(8);
  await expect
    .poll(() =>
      page.evaluate(`(() => {
        const thread = document.querySelector('.phone-thread-messages');
        const whole = document.documentElement;

        return {
          threadRunsPast: thread.scrollHeight > thread.clientHeight,
          threadAtItsEnd:
            thread.scrollHeight - thread.clientHeight - thread.scrollTop <= 1,
          windowScrolls:
            whole.scrollHeight > whole.clientHeight ||
            whole.scrollWidth > whole.clientWidth,
        };
      })()`),
    )
    .toEqual({
      threadRunsPast: true,
      threadAtItsEnd: true,
      windowScrolls: false,
    });
});

test("page.phone-read: in her phone's window, under her message in Messages, Delivered while the chat that shows it is not in front, and Read with the time their chat kept once it is; a message of hers that comes while the person has scrolled away from the chat's end stays Delivered until they scroll back to it", async ({
  page,
}) => {
  const model = await startModelServer();
  const daemon = await startDaemon(quietHome(model));
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const chat = await page.context().newPage();
  const status = page.locator('.phone-thread .bubble-status');

  // The chat's window, which has the focus only once the test says so.
  await chat.addInitScript('document.hasFocus = () => false;');
  model.answer(reply('Hello, Sam.'));
  await page.goto(phoneOf(daemon, 'mira'));
  await page.getByRole('button', {name: 'Messages', exact: true}).click();
  await chat.goto(daemon.url);
  await expect(chat.getByRole('textbox', {name: 'Message Mira'})).toBeVisible();
  await say('Hello.', 'hello');
  await expect(chat.locator('.bubble-theirs .bubble-text')).toHaveText([
    'Hello, Sam.',
  ]);
  await expect(
    page.locator('.phone-thread .bubble-own .bubble-text'),
  ).toHaveText(['Hello, Sam.']);
  await expect(status).toHaveText('Delivered');

  await chat.evaluate("window.dispatchEvent(new Event('focus'))");
  await expect(status.locator('b')).toHaveText('Read');

  const {conversationId} = await conversationOf(wire, 'mira');
  const {messages} = (await wire.history(conversationId)) as {
    readonly messages: readonly {readonly readAt?: string}[];
  };

  await expect(status.locator('time')).toHaveAttribute(
    'datetime',
    messages.at(-1)?.readAt ?? '',
  );
  await expect(status.locator('time')).toHaveText(/\d/u);

  // A chat short enough to scroll, and each read the chat tells.
  const told: string[] = [];
  const hers = chat.locator('.bubble-theirs .bubble-text');

  chat.on('request', request => {
    if (request.method() === 'POST' && request.url().endsWith('/read')) {
      told.push(request.url());
    }
  });
  await chat.setViewportSize({width: 900, height: 420});

  // Each reply is read before the next line is sent: replies that land
  // together are read as one, the newest.
  for (const [at, word] of ['one', 'two', 'three', 'four'].entries()) {
    model.answer(reply(`Reply ${word}.`));
    await say(`Line ${word}.`, word);
    await expect.poll(() => told.length).toBe(at + 1);
  }

  await expect(hers).toHaveCount(5);
  await expect(status.locator('b')).toHaveText('Read');
  await expect.poll(() => told.length).toBe(4);

  // The chat eases to its end as a message arrives: the person scrolls
  // once it rests there.
  await expect
    .poll(() =>
      chat.evaluate(`(() => {
        const scroller = document.querySelector('.messages');

        return scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight;
      })()`),
    )
    .toBeLessThanOrEqual(1);

  // The person scrolls up: what comes at the chat's end is out of view.
  await chat.evaluate(`
    (async () => {
      const scroller = document.querySelector('.messages');

      scroller.dispatchEvent(new WheelEvent('wheel'));
      scroller.scrollTop = 0;
      await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
    })()
  `);
  model.answer(reply('Below the view.'));
  await say('One more.', 'more');
  await expect(hers).toHaveCount(6);
  expect(told).toHaveLength(4);
  await expect(status).toHaveText('Delivered');

  await chat.evaluate(`
    const scroller = document.querySelector('.messages');

    scroller.scrollTop = scroller.scrollHeight;
  `);
  await expect(status.locator('b')).toHaveText('Read');
});
