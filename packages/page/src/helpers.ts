/**
 * The helpers in the settings window: each does one job beside her, with
 * an AI service and model of its own that the home's settings choose, in
 * requests she never sees. The translator, while a character of the home
 * speaks another language than the person, and the world keeper, once a
 * service is connected for it to ask: which of them AI Model offers, what
 * each one's row there says, and its page's choice of a service and that
 * service's model. Nothing here touches the DOM.
 */
import type {CharacterSummary} from '@project02/wire/contract';
import {
  servicesOffered,
  valueNow,
  type ServiceChoice,
} from './settings-model.ts';
import {
  fieldAt,
  home,
  hostRow,
  viewOf,
  type Field,
  type Row,
} from './settings.ts';
import type {Settings, SettingsPage} from './store.ts';
import {translated} from './translator.ts';

/** A helper: its row on AI Model and the page it opens, what that page says, and the rows of the home's settings that choose its service and model. */
export type Helper = {
  /** Its row's name on AI Model, and its page's title. */
  readonly name: string;
  readonly page: SettingsPage;
  /** What its page says under its choice. */
  readonly footer: string;
  /** What its menu offers, and its row on AI Model says, while no service is chosen for it. */
  readonly none: string;
  /** The service it asks, the home's alone. */
  readonly service: Row;
  /** The model of that service it asks, the home's alone. */
  readonly model: Row;
};

/** What does the translating: while no service is chosen for it, the AI model she runs on, in words that never say she does, since she never knows of it. */
export const translator: Helper = {
  name: 'Translator',
  page: {kind: 'translator'},
  footer:
    'Unless you choose one, the AI model she runs on also translates, as a separate request she never sees.',
  none: 'Same AI Model as Hers',
  service: hostRow(home, 'translatorProvider'),
  model: hostRow(home, 'translatorModel'),
};

/** What keeps her world in step with what she writes: nothing, while no service is chosen for it. */
export const worldKeeper: Helper = {
  name: 'World Keeper',
  page: {kind: 'world-keeper'},
  footer:
    'Reads what she writes to you and keeps her world in step with it: when she says she made tea, her world has tea. It is asked once after each turn she writes in, as a separate request she never sees.',
  none: 'Off',
  service: hostRow(home, 'keeperProvider'),
  model: hostRow(home, 'keeperModel'),
};

/** The helpers AI Model offers, in its order: the translator while a character of the home speaks another language, and the world keeper once a service is connected, since until then there is none to choose for it. */
export function helpersOffered(
  settings: Settings,
  characters: readonly CharacterSummary[],
): readonly Helper[] {
  const connected =
    viewOf(settings, home)?.services.some(service => service.connected) ??
    false;

  return [
    ...(translated(characters) ? [translator] : []),
    ...(connected ? [worldKeeper] : []),
  ];
}

/**
 * A helper's choice, as its page offers it: the service the home's
 * settings choose for it, none while none is; the services to choose from,
 * as a character's own menu lists them; and, with one chosen, the helper's
 * model, offered the models that service's own model field suggests, in
 * their words, and showing, while it holds none, the model that service
 * has in the home's settings.
 */
export function helperChoice(
  settings: Settings,
  helper: Helper,
): ServiceChoice {
  const view = viewOf(settings, home);
  const provider =
    view === undefined ? undefined : fieldAt(view, helper.service.place);

  if (view === undefined || provider === undefined) {
    return {options: []};
  }

  const id = valueNow(settings, helper.service, provider);
  const chosen = view.services.find(service => service.id === id);
  const own = fieldAt(view, helper.model.place);
  const its =
    chosen === undefined
      ? undefined
      : fieldAt(view, {kind: 'host', name: chosen.model});

  return {
    ...(chosen === undefined ? {} : {chosen}),
    options: servicesOffered(view, chosen),
    ...(own === undefined || its === undefined
      ? {}
      : {model: modelOffered(own, its)}),
  };
}

/**
 * A helper's model, `own`, as its row draws it: offered the models its
 * service's own model field, `its`, suggests, in their words; and, while
 * it holds none, asking what `its` holds in effect, which the row shows as
 * that field's row does, or, holding none either, says as its empty box
 * does.
 */
function modelOffered(own: Field, its: Field): Field {
  const {suggestedValues, choices, placeholder, effective} = its;
  const offered = {
    ...own,
    ...(suggestedValues === undefined ? {} : {suggestedValues}),
    ...(choices === undefined ? {} : {choices}),
  };

  if (own.authored.configured) {
    return offered;
  }

  return {
    ...offered,
    effective,
    ...(effective.value === undefined && placeholder !== undefined
      ? {placeholder}
      : {}),
  };
}

/** What a helper's row on AI Model says: the service chosen for it, or what its menu says while none is. */
export function helperWords(settings: Settings, helper: Helper): string {
  return helperChoice(settings, helper).chosen?.name ?? helper.none;
}

/**
 * What choosing `value` in a helper's menu changes, each a row and its
 * value, none to unset it: another service takes away the model chosen
 * for the one before, and the menu's none takes away both.
 */
export function helperChanges(
  settings: Settings,
  helper: Helper,
  value: string | undefined,
): readonly {readonly row: Row; readonly value?: string}[] {
  const view = viewOf(settings, home);
  const model =
    view === undefined ? undefined : fieldAt(view, helper.model.place);
  const held =
    model !== undefined &&
    valueNow(settings, helper.model, model) !== undefined;

  return [
    ...(held ? [{row: helper.model}] : []),
    {row: helper.service, ...(value === undefined ? {} : {value})},
  ];
}
