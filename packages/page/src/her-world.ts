/**
 * Her world in the settings window: where she would live, as the preview
 * of her file says it; where she lives, as her page shows it from her
 * world as last read, with its lore, on a page of its own with a page for
 * each passage, and its plugins, each on a page of its own; a plugin's
 * file the person chose for it; and how each read and each answer to the
 * person's act lands in the window. Every name is the daemon's. Nothing
 * here touches the DOM or reads a clock.
 */
import type {
  PluginAddOutcome,
  PluginPreviewOutcome,
  PluginRemoveOutcome,
  WorldOutcome,
  WorldPassage,
  WorldPlugin,
  WorldPreview,
  WorldView,
} from '@project02/wire/contract';
import {parentOf} from './settings-model.ts';
import {settingsOpened, windowPage} from './settings.ts';
import {noticed, type SettingsPage, type WebState} from './store.ts';
import {momentsOf, type Clock, type Form} from './thread-layout.ts';
import {drawnWords} from './world.ts';

/** Where she would live, as the preview of her file draws it. */
export type WorldOffered = {
  readonly name: string;
  /** How the world stands: it comes with her, or it is here already; none for one that is neither. */
  readonly standing?: string;
  /** Its places, a tile each, and how many there are; none while nothing knows them. */
  readonly places?: {
    readonly tiles: WorldPreview['places'];
    readonly count: string;
  };
  /** Its plugins, a tile each, how many there are, and what they may do, a line each; none for a world with no plugin. */
  readonly plugins?: {
    readonly tiles: WorldPreview['plugins'];
    readonly count: string;
    readonly may: WorldPreview['pluginsMay'];
  };
  /** What is known about it: the titles of its passages in its order, on one line, and how many there are; none for a world with no lore. */
  readonly lore?: {
    readonly titles: string;
    readonly count: string;
  };
  /** Why she would live in no world, in the daemon's sentence, for one that is neither. */
  readonly note?: string;
};

/** What her page's World group says of her world as last read: where she is and since when, while she is there, who else lives there, how many passages its lore holds, and its plugins. */
export type WorldShown = {
  readonly now?: readonly Form[];
  readonly others: readonly {readonly id: string; readonly name: string}[];
  /** How many passages its lore holds, as its row says it: none before her world was read, and none for one that knows nothing. */
  readonly passages?: string;
  /** Its package's plugins, then those the person added, once her world was read: none before, and none while she lives in none. */
  readonly plugins?: readonly WorldPlugin[];
};

/** Lore's page as it is drawn: the name of her world as the person reads it, and each passage of its lore in its order, by its name, with its title and its first three words on one line. */
export type LoreShown = {
  readonly world: string;
  readonly passages: readonly {
    readonly name: string;
    readonly title: string;
    readonly words: string;
  }[];
};

/** A plugin's page as it is drawn: the plugin; the name of the world it is in, as the person reads it; and the line under its card, with that world, its version and where it came from. */
export type PluginShown = {
  readonly plugin: WorldPlugin;
  readonly world: string;
  readonly line: string;
};

export function worldOffered({
  name,
  places,
  plugins,
  pluginsMay,
  lore,
  standing,
}: WorldPreview): WorldOffered {
  return {
    name,
    ...(standing.status === 'not_here'
      ? {note: standing.message}
      : {
          standing:
            standing.status === 'comes_with_her'
              ? 'Comes with Her'
              : 'Already Here',
        }),
    ...(places.length === 0
      ? {}
      : {places: {tiles: places, count: counted(places, 'Place')}}),
    ...(plugins.length === 0
      ? {}
      : {
          plugins: {
            tiles: plugins,
            count: counted(plugins, 'Plugin'),
            may: pluginsMay,
          },
        }),
    ...(lore.length === 0
      ? {}
      : {lore: {titles: lore.join(', '), count: counted(lore, 'Passage')}}),
  };
}

/** How many of `items` there are, as a row's value says it: `1 Place`, `3 Places`. */
function counted(items: readonly unknown[], one: string): string {
  return `${String(items.length)} ${one}${items.length === 1 ? '' : 's'}`;
}

/** The character whose world a page shows: her page, Lore and a passage's page, the page of a plugin of her world, and a plugin's file for it. */
export function worldCharacterOf(
  page: SettingsPage | undefined,
): string | undefined {
  switch (page?.kind) {
    case 'character':
    case 'lore':
    case 'passage':
    case 'world-plugin':
    case 'plugin-file':
      return page.characterId;
    default:
      return undefined;
  }
}

/**
 * Her world as a read found it, or why it did not. A page of her world
 * whose passage or plugin the read no longer holds gives way to the page
 * it opens from, as far up as her page, which says why: a passage's page
 * to Lore, Lore with no passage left to hers, and a plugin's page whose
 * plugin was removed, here or anywhere, to hers; so does every page of her
 * world but hers while it could not be read.
 */
export function herWorldRead(
  state: WebState,
  characterId: string,
  outcome: WorldOutcome,
): WebState {
  const {settings} = state;

  if (settings === undefined) {
    return state;
  }

  const read = {
    ...state,
    settings: {
      ...settings,
      worlds: new Map(settings.worlds).set(characterId, outcome),
    },
  };
  const page = windowPage(state);

  if (page === undefined || worldCharacterOf(page) !== characterId) {
    return read;
  }

  const stands = standing(page, outcome);

  return stands === page ? read : settingsOpened(read, stands);
}

/** The page of her world that stands once `world` is read: `page` while `world` has what it shows, else the page it opens from, judged the same way. */
function standing(page: SettingsPage, world: WorldOutcome): SettingsPage {
  const up = parentOf(page);

  return up === undefined || shows(page, world) ? page : standing(up, world);
}

/** Whether `world` as read has what `page` shows: Lore while it knows anything, a passage's page while it holds the passage, a plugin's page while it lists the plugin, and a plugin's file while it was read. */
function shows(page: SettingsPage, world: WorldOutcome): boolean {
  switch (page.kind) {
    case 'lore':
      return loreShownOf(world) !== undefined;
    case 'passage':
      return passageOf(world, page.passage) !== undefined;
    case 'world-plugin':
      return pluginShownOf(world, page.pluginId) !== undefined;
    case 'plugin-file':
      return world.status === 'ok';
    default:
      return true;
  }
}

/** What her page shows of `world`, at the viewer's `clock`, her words marked with `language`: nothing while it was not read. */
export function worldShown(
  world: WorldOutcome | undefined,
  characterId: string,
  clock: Clock,
  language?: string,
): WorldShown {
  if (world?.status !== 'ok') {
    return {others: []};
  }

  const her = world.characters.find(held => held.id === characterId);
  const place = world.places.find(held => held.id === her?.place);

  return {
    ...(her === undefined || place === undefined
      ? {}
      : {
          now: [
            drawnWords(place.name, language),
            {text: `, since ${momentsOf(clock)(her.since)}`},
          ],
        }),
    others: world.characters
      .filter(held => held.id !== characterId)
      .map(held => ({id: held.id, name: held.displayName})),
    ...(world.lore.length === 0
      ? {}
      : {passages: counted(world.lore, 'Passage')}),
    plugins: world.plugins,
  };
}

/** The name of her world as the person reads it. */
export function worldNameOf(world: WorldView): string {
  return drawnWords(world.name).text;
}

/** The page of the plugin `pluginId` of her world, as last read: none while it does not list the plugin. */
export function pluginShownOf(
  world: WorldOutcome | undefined,
  pluginId: string,
): PluginShown | undefined {
  if (world?.status !== 'ok') {
    return undefined;
  }

  const plugin = world.plugins.find(listed => listed.id === pluginId);
  const name = worldNameOf(world);

  return plugin === undefined
    ? undefined
    : {
        plugin,
        world: name,
        line: `In ${name}. Version ${plugin.version}, ${plugin.added ? 'from a file' : 'comes with the world'}.`,
      };
}

/** Lore's page, from her world as last read: none while it knows nothing. */
export function loreShownOf(
  world: WorldOutcome | undefined,
): LoreShown | undefined {
  return world?.status !== 'ok' || world.lore.length === 0
    ? undefined
    : {
        world: worldNameOf(world),
        passages: world.lore.map(({name, title, words}) => ({
          name,
          title,
          words: words.slice(0, 3).join(', '),
        })),
      };
}

/** The passage of her world's lore named `passage`, as last read: none while her world does not hold it. */
export function passageOf(
  world: WorldOutcome | undefined,
  passage: string,
): WorldPassage | undefined {
  return world?.status === 'ok'
    ? world.lore.find(held => held.name === passage)
    : undefined;
}

type PluginFile = Extract<SettingsPage, {kind: 'plugin-file'}>;

/**
 * A plugin's file the person chose for her world, and what the daemon
 * said of it: the window shows the offer, keeping the file's text to send
 * again only when it holds a plugin.
 */
export function pluginFilePreviewed(
  state: WebState,
  characterId: string,
  file: {readonly name: string; readonly text?: string},
  preview: PluginPreviewOutcome,
): WebState {
  return windowPage(state) === undefined
    ? state
    : settingsOpened(state, {
        kind: 'plugin-file',
        characterId,
        fileName: file.name,
        ...(preview.status === 'ok' && file.text !== undefined
          ? {text: file.text}
          : {}),
        preview,
      });
}

/**
 * How adding the plugin of the offer `asked` ended, heard by that offer
 * while its file is still the one shown: added, the window opens the
 * plugin's page and the file goes with the offer; otherwise the offer
 * stays and says why, in the daemon's words. An offer the person has left
 * is not answered in its place: what kept the plugin out is a notice.
 */
export function pluginFileAdded(
  state: WebState,
  asked: PluginFile,
  outcome: PluginAddOutcome,
): WebState {
  const page = windowPage(state);
  const shown =
    page?.kind === 'plugin-file' &&
    page.characterId === asked.characterId &&
    page.fileName === asked.fileName &&
    page.text === asked.text
      ? page
      : undefined;

  if (outcome.status === 'ok') {
    return shown === undefined
      ? state
      : settingsOpened(state, {
          kind: 'world-plugin',
          characterId: asked.characterId,
          pluginId: outcome.id,
        });
  }

  return shown === undefined
    ? noticed(state, outcome.message)
    : settingsOpened(state, {...shown, problem: outcome.message});
}

/**
 * How removing the plugin `pluginId` of her world ended: removed, its page
 * gives way to hers; otherwise its page, still asking, says why in the
 * daemon's words, and once the person has left it, a notice does.
 */
export function pluginRemoveEnded(
  state: WebState,
  characterId: string,
  pluginId: string,
  outcome: PluginRemoveOutcome,
): WebState {
  const page = windowPage(state);
  const its =
    page?.kind === 'world-plugin' &&
    page.characterId === characterId &&
    page.pluginId === pluginId
      ? page
      : undefined;

  if (outcome.status === 'ok') {
    return its === undefined
      ? state
      : settingsOpened(state, {kind: 'character', characterId});
  }

  return its?.removing === undefined
    ? noticed(state, outcome.message)
    : settingsOpened(state, {...its, removing: {problem: outcome.message}});
}
