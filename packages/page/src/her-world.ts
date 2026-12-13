/**
 * Her world in the settings window: where she would live, as the preview
 * of her file says it, and where she lives, as her page shows it from her
 * world as last read. Every name is the daemon's. Nothing here touches the
 * DOM or reads a clock.
 */
import type {WorldOutcome, WorldPreview} from '@project02/wire/contract';
import type {SettingsPage, WebState} from './store.ts';
import type {Clock, Form} from './thread-layout.ts';
import {drawnWords, momentsOf} from './world.ts';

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
  /** Why she would live in no world, in the daemon's sentence, for one that is neither. */
  readonly note?: string;
};

/** What her page's World group says of her world as last read: where she is and since when, while she is there, and who else lives there. */
export type WorldShown = {
  readonly now?: readonly Form[];
  readonly others: readonly {readonly id: string; readonly name: string}[];
};

export function worldOffered({
  name,
  places,
  plugins,
  pluginsMay,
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
  };
}

/** How many of `items` there are, as a row's value says it: `1 Place`, `3 Places`. */
function counted(items: readonly unknown[], one: string): string {
  return `${String(items.length)} ${one}${items.length === 1 ? '' : 's'}`;
}

/** The character whose world a page shows: her page. */
export function worldCharacterOf(
  page: SettingsPage | undefined,
): string | undefined {
  return page?.kind === 'character' ? page.characterId : undefined;
}

/** Her world as a read found it, or why it did not. */
export function herWorldRead(
  state: WebState,
  characterId: string,
  outcome: WorldOutcome,
): WebState {
  const {settings} = state;

  return settings === undefined
    ? state
    : {
        ...state,
        settings: {
          ...settings,
          worlds: new Map(settings.worlds).set(characterId, outcome),
        },
      };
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
  };
}
