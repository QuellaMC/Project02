/**
 * Her world on her page, for a character whose package names one: where
 * she lives, a menu of the worlds here saved at the choice; where she is
 * right now and since when; who else lives there; and its plugins, each
 * opening its page, and Add a Plugin, which previews a plugin's file the
 * person chose. Where she is comes from her world as last read; while she
 * is in none, her page says why under its header.
 */
import {pluginShownOf, worldNameOf, worldShown} from './her-world.ts';
import {
  BackButton,
  Cell,
  Face,
  FileButton,
  FilePreview,
  Group,
  Label,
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
import {characterName, type SettingsPage} from './store.ts';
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
  const language = ctx.state.health?.characters.find(
    held => held.id === characterId,
  )?.language;
  const {locale, timeZone} = Intl.DateTimeFormat().resolvedOptions();
  const clock: Clock = {now: Date.now(), locale, timeZone};
  const {now, others, plugins} = worldShown(
    ctx.settings.worlds.get(characterId),
    characterId,
    clock,
    language,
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
