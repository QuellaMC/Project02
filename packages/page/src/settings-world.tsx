/**
 * Her world on her page, for a character whose package names one: where
 * she lives, a menu of the worlds here saved at the choice; where she is
 * right now and since when; who else lives there; what is known about it,
 * opening Lore, which lists its passages, each opening its own page; and
 * its plugins, each opening its page, and Add a Plugin, which previews a
 * plugin's file the person chose. Where she is and what is known about her
 * world come from her world as last read; while she is in none, her page
 * says why under its header.
 */
import {useId} from 'react';

import {Face} from './faces.tsx';
import {
  loreShownOf,
  passageOf,
  pluginShownOf,
  worldNameOf,
  worldShown,
} from './her-world.ts';
import {
  BackButton,
  Cell,
  FileButton,
  FilePreview,
  Group,
  Label,
  LinkCell,
  MayGroup,
  NameCard,
  RemoveAsked,
  SubHeader,
  Tile,
  TileStrip,
  WakeGroup,
} from './settings-controls.tsx';
import {MenuRow, type Ctx} from './settings-fields.tsx';
import {menuChoices, valueNow} from './settings-model.ts';
import {
  characterTarget,
  fieldAt,
  hostRow,
  scriptFileTypes,
  type OkView,
} from './settings.ts';
import {characterName, type SettingsPage, type WebState} from './store.ts';
import type {Clock} from './thread-layout.ts';

export function HerWorldGroup({
  ctx,
  characterId,
  view,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
  readonly view: OkView;
}) {
  const row = hostRow(characterTarget(characterId), 'livesIn');
  const field = fieldAt(view, row.place);

  if (field === undefined) {
    return null;
  }

  const {session} = ctx;
  const value = valueNow(ctx.settings, row, field);
  const {locale, timeZone} = Intl.DateTimeFormat().resolvedOptions();
  const clock: Clock = {now: Date.now(), locale, timeZone};
  const {now, others, passages, plugins} = worldShown(
    ctx.settings.worlds.get(characterId),
    characterId,
    clock,
    languageOf(ctx.state, characterId),
  );

  return (
    <Group title="World">
      <MenuRow
        ctx={ctx}
        row={row}
        field={field}
        value={value}
        options={menuChoices(field, value)}
        onChoose={chosen => {
          void session.choose(row, chosen);
        }}
      />
      {now === undefined ? null : (
        <Cell>
          <Label name="Right Now" />
          <span className="value">
            {now.map((part, at) => (
              <span key={at} lang={part.lang}>
                {part.text}
              </span>
            ))}
          </span>
        </Cell>
      )}
      {others.length === 0 ? null : (
        <Cell>
          <Label name="Lives With" />
          <span className="value lives-with">
            {others.map(her => (
              <span key={her.id}>
                <Face id={her.id} name={her.name} size="bar" />
                <span>{her.name}</span>
              </span>
            ))}
          </span>
        </Cell>
      )}
      {passages === undefined ? null : (
        <LinkCell
          value={passages}
          onClick={() => {
            session.goTo({kind: 'lore', characterId});
          }}
        >
          <Label name="Lore" />
        </LinkCell>
      )}
      {plugins === undefined ? null : (
        <>
          <TileStrip
            tiles={plugins}
            onOpen={pluginId => {
              session.goTo({kind: 'world-plugin', characterId, pluginId});
            }}
          />
          <FileButton
            className="cell cell-link"
            accept={scriptFileTypes}
            onChoose={file => {
              void session.choosePluginFile(characterId, file);
            }}
          >
            <span className="line line-plain">
              <Tile icon="plus" tint="blue" />
              <span className="label value-link">Add a Plugin</span>
            </span>
          </FileButton>
        </>
      )}
    </Group>
  );
}

/**
 * Lore, under her page: what she knows about her world, a row for each
 * passage in its order, its title and its first words, each opening the
 * passage. Nothing here changes.
 */
export function LorePage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: Extract<SettingsPage, {kind: 'lore'}>;
}) {
  const {state, settings, session} = ctx;
  const {characterId} = page;
  const lore = loreShownOf(settings.worlds.get(characterId));

  if (lore === undefined) {
    return null;
  }

  const her = characterName(state, characterId);
  const language = languageOf(state, characterId);

  return (
    <>
      <SubHeader
        back={her}
        onBack={() => {
          session.goTo({kind: 'character', characterId});
        }}
        title="Lore"
        blurb={`What ${her} knows about ${lore.world}. It comes to her mind when your words touch it.`}
      />
      <Group>
        {lore.passages.map(passage => (
          <LinkCell
            key={passage.name}
            onClick={() => {
              session.goTo({
                kind: 'passage',
                characterId,
                passage: passage.name,
              });
            }}
          >
            <span className="lore-title" lang={language}>
              {passage.title}
            </span>
            <span className="value lore-words" lang={language}>
              {passage.words}
            </span>
          </LinkCell>
        ))}
      </Group>
    </>
  );
}

/**
 * A passage of her world's lore, under Lore: its title, the words that
 * bring it to her mind, and the passage as written. Nothing here changes.
 */
export function PassagePage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: Extract<SettingsPage, {kind: 'passage'}>;
}) {
  const {state, settings, session} = ctx;
  const {characterId} = page;
  const passage = passageOf(settings.worlds.get(characterId), page.passage);

  if (passage === undefined) {
    return null;
  }

  const language = languageOf(state, characterId);

  return (
    <>
      <SubHeader
        back="Lore"
        onBack={() => {
          session.goTo({kind: 'lore', characterId});
        }}
        title={passage.title}
        lang={language}
      />
      <WordPills
        title="Comes to Mind With"
        words={passage.words}
        lang={language}
      />
      <Prose text={passage.text} lang={language} />
    </>
  );
}

/** Words under `title`, a pill each, which nothing changes, in `lang` when it is known. */
function WordPills({
  title,
  words,
  lang,
}: {
  readonly title: string;
  readonly words: readonly string[];
  readonly lang: string | undefined;
}) {
  const id = useId();

  return (
    <section className="group">
      <h3 className="group-title" id={id}>
        {title}
      </h3>
      <ul className="word-pills" aria-labelledby={id}>
        {words.map((word, at) => (
          <li key={at} className="word-pill" lang={lang}>
            {word}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Long text in a card, which nothing changes, its line breaks and blank lines as written, in `lang` when it is known. */
function Prose({
  text,
  lang,
}: {
  readonly text: string;
  readonly lang: string | undefined;
}) {
  return (
    <p className="panel prose" lang={lang}>
      {text}
    </p>
  );
}

/** The language she speaks, when she has one of her own, which her words on these pages are marked with. */
function languageOf(state: WebState, characterId: string): string | undefined {
  return state.health?.characters.find(held => held.id === characterId)
    ?.language;
}

/**
 * A plugin's page under hers: its tile and name, with the world it is in,
 * its version and where it came from; what it may do; Can Wake Her Up for
 * a plugin that says it wakes her; and Remove Plugin for one the person
 * added.
 */
export function WorldPluginPage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: Extract<SettingsPage, {kind: 'world-plugin'}>;
}) {
  const {state, settings, session} = ctx;
  const {characterId} = page;
  const shown = pluginShownOf(settings.worlds.get(characterId), page.pluginId);

  if (shown === undefined) {
    return null;
  }

  const {plugin} = shown;

  return (
    <>
      <SubHeader
        back={characterName(state, characterId)}
        onBack={() => {
          session.goTo({kind: 'character', characterId});
        }}
        title={plugin.name}
        blurb={plugin.summary}
      />
      <NameCard
        icon={plugin.icon}
        tint={plugin.tint}
        name={plugin.name}
        line={shown.line}
      />
      <MayGroup title="It May" lines={plugin.itMay} />
      {plugin.wakes ? (
        <WakeGroup
          on={plugin.mayWake}
          onToggle={() => {
            void session.letPluginWake(characterId, plugin.id, !plugin.mayWake);
          }}
        />
      ) : null}
      {plugin.added ? (
        <RemoveAsked
          label="Remove Plugin…"
          name={plugin.name}
          leaves={shown.world}
          removing={page.removing}
          onAsk={() => {
            session.goTo({...page, removing: {}});
          }}
          onRemove={() => {
            void session.removePlugin(characterId, plugin.id);
          }}
          onCancel={() => {
            session.goTo({
              kind: 'world-plugin',
              characterId,
              pluginId: plugin.id,
            });
          }}
        />
      ) : null}
    </>
  );
}

/**
 * A plugin's file the person chose for her world: what the plugin is and
 * may do, and that nobody read it, as the daemon previews it; or why the
 * file holds no plugin. Adding it opens its page; Cancel and the way back
 * go to her page.
 */
export function PluginFilePage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: Extract<SettingsPage, {kind: 'plugin-file'}>;
}) {
  const {state, settings, session} = ctx;
  const {characterId} = page;
  const world = settings.worlds.get(characterId);

  if (world?.status !== 'ok') {
    return null;
  }

  const toHer = () => {
    session.goTo({kind: 'character', characterId});
  };

  return (
    <FilePreview
      what="plugin"
      fileName={page.fileName}
      preview={page.preview}
      back={
        <BackButton label={characterName(state, characterId)} onClick={toHer} />
      }
      add={`Add to ${worldNameOf(world)}`}
      problem={page.problem}
      onAdd={() => {
        void session.addPluginFile();
      }}
      onChoose={file => {
        void session.choosePluginFile(characterId, file);
      }}
      onCancel={toHer}
    />
  );
}
