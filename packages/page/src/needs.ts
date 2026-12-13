/**
 * Her needs in the settings window: which pages show them, what her Needs
 * page shows of what the daemon last said of them, and how each read, and
 * the person's switch and speeds, land in the window. Every word the person
 * reads of a need is the daemon's; the page works none of them out.
 * Nothing here touches the DOM or reads a clock.
 */
import type {GatewayEvent, Need, NeedsOutcome} from '@project02/wire/contract';
import type {Option} from './settings-model.ts';
import type {SettingsPage, WebState} from './store.ts';
import type {Clock, Form} from './thread-layout.ts';
import {drawnWords, livingOf} from './world.ts';

/** Her needs as a read, or the daemon's answer to the person's change, found them. */
export type HerNeeds = Extract<NeedsOutcome, {status: 'ok'}>;

/** What the person changes of her needs: the switch, or the speed one of them grows at. */
export type NeedsChange =
  {readonly on: boolean} | {readonly need: string; readonly speed: string};

/** What her Needs page shows. */
export type NeedsShown = {
  readonly on: boolean;
  readonly herNow: HerNow;
  readonly needs: readonly NeedShown[];
  /** Where each step but the first begins, along a bar as long as the strongest a need gets. */
  readonly breaks: readonly number[];
  /** The speeds a need grows at, as its menu offers them. */
  readonly speeds: readonly Option[];
};

/** Right Now's first row: her face, by her id and name; what she is doing where she is, each part marked with her language when it is in hers; and since when. */
export type HerNow = {
  readonly id: string;
  readonly name: string;
  readonly where: readonly Form[];
  readonly since: string;
};

/** A need, with the word of the step its strength is at, `felt` while that is past the first step. */
export type NeedShown = Need & {readonly word: string; readonly felt: boolean};

/** The character whose needs a page shows: her page, and her Needs page. */
export function needsCharacterOf(
  page: SettingsPage | undefined,
): string | undefined {
  switch (page?.kind) {
    case 'character':
    case 'remove':
    case 'needs':
      return page.characterId;
    default:
      return undefined;
  }
}

/**
 * Whether what the stream says calls for her needs to be read again: as
 * her world's window reads her world again, on any world's change, since
 * her needs name no world; on a turn of hers beginning or ending; and on
 * health changing.
 */
export function needsAgain(characterId: string, event: GatewayEvent): boolean {
  switch (event.kind) {
    case 'world_changed':
    case 'health_changed':
      return true;
    case 'turn_running':
    case 'turn_completed':
      return event.characterId === characterId;
    default:
      return false;
  }
}

/** Her needs as a read, or the daemon's answer to the person's change, found them, or why they were not. */
export function needsRead(
  state: WebState,
  characterId: string,
  outcome: NeedsOutcome,
): WebState {
  const {settings} = state;

  return settings === undefined
    ? state
    : {
        ...state,
        settings: {
          ...settings,
          needs: new Map(settings.needs).set(characterId, outcome),
        },
      };
}

/** The person's change, shown at once: what the daemon answers lands as a read does. */
export function needsChanged(
  state: WebState,
  characterId: string,
  change: NeedsChange,
): WebState {
  const held = state.settings?.needs.get(characterId);

  if (held?.status !== 'ok') {
    return state;
  }

  return needsRead(
    state,
    characterId,
    'on' in change
      ? {...held, on: change.on}
      : {
          ...held,
          needs: held.needs.map(need =>
            need.id === change.need ? {...need, speed: change.speed} : need,
          ),
        },
  );
}

/** What her Needs page shows of `needs`, at the viewer's `clock`, her words marked with `language`. */
export function needsShown(
  needs: HerNeeds,
  clock: Clock,
  language?: string,
): NeedsShown {
  const {id, name, busy, since} = livingOf(needs.her, clock, language);
  const place = drawnWords(needs.where, language);
  const [first, ...steps] = needs.steps;

  return {
    on: needs.on,
    herNow: {
      id,
      name,
      where:
        busy === undefined
          ? [{text: 'At '}, place]
          : busy.kind === 'asleep'
            ? [{text: 'Asleep at '}, place]
            : [busy.what, {text: ' at '}, place],
      since,
    },
    needs: needs.needs.map(need => ({
      ...need,
      word: needs.steps.find(step => step.id === need.step)?.name ?? '',
      felt: need.step !== first?.id,
    })),
    breaks: steps.map(step => step.from),
    speeds: needs.speeds.map(speed => ({value: speed.id, label: speed.name})),
  };
}
