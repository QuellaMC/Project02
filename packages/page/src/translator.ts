/**
 * The translator in the settings window, for a character who speaks
 * another language than the person: whether anything of it shows, her
 * language and the person's as their menus offer them, and her words and
 * phrases as her Translation Notes page shows them. What does the
 * translating is one of the helpers AI Model offers, as helpers.ts says.
 * She never sees any of it. Nothing here touches the DOM.
 */
import type {CharacterSummary} from '@project02/wire/contract';
import {menuChoices, valueNow, type Option} from './settings-model.ts';
import {
  characterTarget,
  fieldAt,
  home,
  hostRow,
  rowKey,
  viewOf,
  type Field,
  type Row,
} from './settings.ts';
import type {Settings} from './store.ts';

/** Whether a character of the home speaks another language: until one does, nothing of the translator shows. */
export function translated(characters: readonly CharacterSummary[]): boolean {
  return characters.some(character => character.language !== undefined);
}

/**
 * A language under its own name as the browser knows it, such as 日本語
 * for `ja`; its tag where the browser knows no name for it.
 */
export function languageName(tag: string): string {
  try {
    return new Intl.DisplayNames([tag], {type: 'language'}).of(tag) ?? tag;
  } catch {
    // A tag the browser cannot read names no language it knows.
    return tag;
  }
}

/** The language the person reads, the home's: Automatic while none is chosen. */
export const yourLanguageRow: Row = hostRow(home, 'userLanguage');

/**
 * The language she speaks, hers alone: the one her package brought or the
 * person chose her.
 */
export function herLanguageRow(characterId: string): Row {
  return hostRow(characterTarget(characterId), 'language');
}

/** What her menu says while she has no language of her own: she answers in the one the person writes. */
export const anyLanguage = 'Any Language';

/**
 * The language of `row`, hers or the person's, as its menu offers it once
 * the view it is in is read: the language chosen, none while none is, and
 * the languages its field suggests under the names it gives them, then
 * the one it holds when it suggests no such, under that language's own
 * name.
 */
export function languageAt(
  settings: Settings,
  row: Row,
):
  | {
      readonly field: Field;
      readonly value?: string;
      readonly options: readonly Option[];
    }
  | undefined {
  const view = viewOf(settings, row.target);
  const field = view === undefined ? undefined : fieldAt(view, row.place);

  if (field === undefined) {
    return undefined;
  }

  const value = valueNow(settings, row, field);

  return {
    field,
    ...(value === undefined ? {} : {value}),
    options: menuChoices(field, value, languageName),
  };
}

/** One of her words and how the person reads it, or what it means. */
export type Note = {readonly hers: string; readonly shown: string};

/** The most words and phrases she can have: at as many, Add a Note is not offered. */
export const mostNotes = 100;

/** The most characters either box of a note holds, one line each. */
export const noteLimit = 200;

/** The most characters how she sounds holds. */
export const toneLimit = 1000;

/** Her words and phrases, hers alone. */
export function wordsRow(characterId: string): Row {
  return hostRow(characterTarget(characterId), 'translationWords');
}

/** How she sounds, hers alone. */
export function toneRow(characterId: string): Row {
  return hostRow(characterTarget(characterId), 'translationTone');
}

/**
 * Her words and phrases as her Translation Notes page shows them: what is
 * typed there and not yet saved, a note with a box still empty among
 * them, else what her settings hold.
 */
export function notesShown(
  settings: Settings,
  characterId: string,
): readonly Note[] {
  const typed = settings.edits.get(rowKey(wordsRow(characterId)));

  return typed === undefined
    ? notesHeld(settings, characterId)
    : notesOf(JSON.parse(typed) as unknown);
}

/** Her words and phrases as her settings hold them, which her package brought unless the person changed them. */
export function notesHeld(
  settings: Settings,
  characterId: string,
): readonly Note[] {
  const row = wordsRow(characterId);
  const view = viewOf(settings, row.target);

  return notesOf(
    view === undefined ? undefined : fieldAt(view, row.place)?.effective.value,
  );
}

/** Her notes as the page keeps them while they are typed and not saved. */
export function notesText(notes: readonly Note[]): string {
  return JSON.stringify(notes.map(({hers, shown}) => ({hers, shown})));
}

/** Each pair of words a value holds, as a note; what is no pair is none. */
function notesOf(value: unknown): readonly Note[] {
  const entries: readonly unknown[] = Array.isArray(value) ? value : [];

  return entries.flatMap(entry =>
    typeof entry === 'object' &&
    entry !== null &&
    'hers' in entry &&
    'shown' in entry &&
    typeof entry.hers === 'string' &&
    typeof entry.shown === 'string'
      ? [{hers: entry.hers, shown: entry.shown}]
      : [],
  );
}
