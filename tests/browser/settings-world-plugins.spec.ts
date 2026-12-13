import {expect, type Locator, type Page} from '@playwright/test';

import {startDaemon} from '../conformance/harness/daemon.ts';
import {
  configJson,
  createHome,
  passageMd,
  pluginJs,
  worldJson,
} from '../conformance/harness/home.ts';
import {startModelServer} from '../conformance/harness/model-server.ts';
import {wireOf} from '../conformance/harness/wire.ts';
import {test} from './fixture.ts';

/**
 * Mira, her heartbeat off, living in the yard, a world of the home's whose
 * package holds The Barge, which says it wakes her and never rings, and
 * Weather, which does not say it wakes her; and its lore folder, holding
 * the files `lore` names, none unless it names some.
 */
async function yardHome(lore: Readonly<Record<string, string>> = {}) {
  const model = await startModelServer();

  return startDaemon(
    createHome({
      'config.json': configJson({
        project02: {...model.settings, userDisplayName: 'Sam'},
      }),
      'character-data': {
        mira: {
          'config.json': configJson({
            project02: {livesIn: 'the-yard', heartbeat: 'off'},
          }),
        },
      },
      worlds: {
        'the-yard': {
          'project02.world.json': worldJson({
            id: 'the-yard',
            name: 'The Yard',
            places: [
              {id: 'garden', name: 'The Garden', icon: 'leaf', tint: 'green'},
            ],
          }),
          plugins: {
            'barge.js': pluginJs(
              'barge',
              'The Barge',
              'export function tells() { return null; }',
              {
                summary: 'Supplies at the quay every week',
                icon: 'box',
                tint: 'brown',
                wakes: true,
              },
            ),
            'weather.js': pluginJs('weather', 'Weather', ''),
          },
          lore,
        },
      },
    }),
  );
}

/** Her page in the settings window, from her chat's gear. */
async function herPage(page: Page): Promise<void> {
  await page.getByRole('button', {name: 'Settings for Mira'}).click();
  await expect(page.getByRole('switch', {name: 'Mira is on'})).toBeVisible();
}

/** The World group on her page. */
function worldGroup(page: Page): Locator {
  return page.locator('.group', {
    has: page.getByRole('heading', {name: 'World', exact: true}),
  });
}

/** The icons of her world's plugins in her World group. */
function strip(page: Page): Locator {
  return worldGroup(page).locator('.strip').getByRole('button');
}

/** The row in her World group that opens Lore. */
function loreRow(page: Page): Locator {
  return worldGroup(page).getByRole('button', {name: /^Lore/u});
}

/** The file chooser Add a Plugin opens, given a plugin's file of this name and text. */
async function choosePlugin(
  page: Page,
  name: string,
  text: string,
): Promise<void> {
  const chooser = page.waitForEvent('filechooser');

  await worldGroup(page).getByRole('button', {name: 'Add a Plugin'}).click();
  await (
    await chooser
  ).setFiles({name, mimeType: 'text/javascript', buffer: Buffer.from(text)});
}

test('page.world-plugins: her World group shows the plugins of her world, and no Lore for a world that knows nothing; each plugin opens its page, which says the world it is in, its version and that it comes with the world, and what it may do; Can Wake Her Up off is what the daemon then says of it; a plugin her world comes with has no Remove Plugin, and one that does not say it wakes her has no Can Wake Her Up', async ({
  page,
}) => {
  const daemon = await yardHome();
  const wake = page.getByRole('switch', {name: 'Can Wake Her Up'});

  await page.goto(daemon.url);
  await herPage(page);
  await expect(strip(page)).toHaveText(['The Barge', 'Weather']);
  await expect(loreRow(page)).toHaveCount(0);
  await strip(page).filter({hasText: 'The Barge'}).click();
  await expect(page.getByRole('heading', {name: 'The Barge'})).toBeVisible();
  await expect(page.getByText('Supplies at the quay every week')).toBeVisible();
  await expect(
    page.getByText('In The Yard. Version 1.0.0, comes with the world.'),
  ).toBeVisible();
  await expect(
    page
      .locator('.group', {has: page.getByRole('heading', {name: 'It May'})})
      .locator('.label'),
  ).toHaveText([
    'Keep its own data',
    'Tell her what is happening there',
    'Wake her when something happens',
  ]);
  await expect(wake).toBeChecked();
  await wake.click();
  await expect(wake).not.toBeChecked();
  expect(await wireOf(daemon).world('mira')).toMatchObject({
    plugins: [{id: 'barge', mayWake: false}, {id: 'weather'}],
  });
  await expect(page.getByRole('button', {name: /^Remove Plugin/u})).toHaveCount(
    0,
  );

  await page
    .getByRole('main')
    .getByRole('button', {name: 'Mira', exact: true})
    .click();
  await strip(page).filter({hasText: 'Weather'}).click();
  await expect(page.getByRole('heading', {name: 'Weather'})).toBeVisible();
  await expect(wake).toHaveCount(0);
});

test("page.world-lore: her World group says how many passages her world's lore holds and opens Lore, which says whose and which world's it is and lists each passage in her world's order with its first three words; a passage opens with each of its words in a pill and its text with its paragraphs as written; its way back goes to Lore, and Lore's to her page", async ({
  page,
}) => {
  const daemon = await yardHome({
    'bench.md': passageMd(
      'The Bench',
      ['bench', 'barn door', 'wobble', 'grandfather'],
      'Grandfather built the bench from the old barn door.\n\nIt wobbles if two sit at one end.',
    ),
    'gate.md': passageMd(
      'The Gate',
      ['gate', 'latch'],
      'The gate sticks in wet weather.',
    ),
    'hens.md': passageMd(
      'The Hens',
      ['hens'],
      'Three hens, each named after an aunt.',
    ),
  });
  const rows = page.getByRole('main').locator('.panel').getByRole('button');
  const lore = page.getByRole('heading', {name: 'Lore', exact: true});

  await page.goto(daemon.url);
  await herPage(page);
  await expect(loreRow(page).locator('.value')).toHaveText('3 Passages');
  await loreRow(page).click();
  await expect(lore).toBeVisible();
  await expect(
    page.getByText(
      'What Mira knows about The Yard. It comes to her mind when your words touch it.',
    ),
  ).toBeVisible();
  await expect(rows.locator('.lore-title')).toHaveText([
    'The Bench',
    'The Gate',
    'The Hens',
  ]);
  await expect(rows.locator('.lore-words')).toHaveText([
    'bench, barn door, wobble',
    'gate, latch',
    'hens',
  ]);

  await rows.filter({hasText: 'The Bench'}).click();
  await expect(page.getByRole('heading', {name: 'The Bench'})).toBeVisible();
  await expect(
    page.getByRole('list', {name: 'Comes to Mind With'}).getByRole('listitem'),
  ).toHaveText(['bench', 'barn door', 'wobble', 'grandfather']);
  await expect(page.locator('.prose')).toHaveJSProperty(
    'innerText',
    'Grandfather built the bench from the old barn door.\n\nIt wobbles if two sit at one end.',
  );

  await page.getByRole('button', {name: 'Lore', exact: true}).click();
  await expect(lore).toBeVisible();
  await page
    .getByRole('main')
    .getByRole('button', {name: 'Mira', exact: true})
    .click();
  await expect(loreRow(page)).toBeVisible();
});

test("page.world-plugins-from-file: Add a Plugin shows a plugin's file, what it is and may do and that nobody read it, and adds nothing until Add to the world, which adds it from a file and opens its page; a file of the id of a plugin her world comes with is refused there in the daemon's words; Remove Plugin asks, then takes it from her World group", async ({
  page,
}) => {
  const daemon = await yardHome();
  const wire = wireOf(daemon);
  const plugins = async () =>
    ((await wire.world('mira')) as {readonly plugins: readonly unknown[]})
      .plugins;

  await page.goto(daemon.url);
  await herPage(page);
  await choosePlugin(page, 'weather.js', pluginJs('weather', 'Rain', ''));
  await expect(page.getByRole('alert')).toHaveText(
    'Her world comes with a plugin of the same id, Weather.',
  );

  await page.getByRole('button', {name: 'Cancel'}).click();
  await choosePlugin(
    page,
    'market-day.js',
    pluginJs(
      'market',
      'Market Day',
      'export function tells() { return null; }',
      {
        summary: 'A market on the quay every Saturday',
        icon: 'bag',
        tint: 'orange',
      },
    ),
  );
  await expect(page.getByRole('heading', {name: 'Market Day'})).toBeVisible();
  await expect(page.getByText('Version 1.0.0 · market-day.js')).toBeVisible();
  await expect(
    page.getByText('A market on the quay every Saturday'),
  ).toBeVisible();
  await expect(
    page.getByText('Tell her what is happening there'),
  ).toBeVisible();
  await expect(
    page.getByText(
      'Nobody at Project02 has read this plugin. Add it only if it comes from someone you trust.',
    ),
  ).toBeVisible();
  expect(await plugins()).toMatchObject([{id: 'barge'}, {id: 'weather'}]);

  await page.getByRole('button', {name: 'Add to The Yard'}).click();
  await expect(
    page.getByText('In The Yard. Version 1.0.0, from a file.'),
  ).toBeVisible();
  expect(await plugins()).toMatchObject([
    {id: 'barge'},
    {id: 'weather'},
    {id: 'market', added: true},
  ]);

  await page.getByRole('button', {name: /^Remove Plugin/u}).click();
  await expect(
    page.getByRole('alertdialog', {name: 'Remove Market Day?'}),
  ).toHaveAccessibleDescription(
    'It leaves The Yard, and everything it kept is deleted with it.',
  );
  await page
    .getByRole('alertdialog')
    .getByRole('button', {name: 'Remove', exact: true})
    .click();
  await expect(page.getByRole('switch', {name: 'Mira is on'})).toBeVisible();
  await expect(strip(page)).toHaveText(['The Barge', 'Weather']);
  expect(await plugins()).toMatchObject([{id: 'barge'}, {id: 'weather'}]);
});
