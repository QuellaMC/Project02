/**
 * A character file the person chose: who she is, with her face as her file
 * draws it, and what adding her would do, as the daemon previews it, or why
 * she cannot be added from it. Adding her opens her page; Cancel goes back
 * where the file was chosen from.
 */
import type {WorldPreview} from '@project02/wire/contract';
import {Face, Pictures} from './faces.tsx';
import {worldOffered} from './her-world.ts';
import {
  Cell,
  FileButton,
  Group,
  Label,
  MayGroup,
  PageHeader,
  SolidTile,
  Tile,
} from './settings-controls.tsx';
import type {Ctx} from './settings-fields.tsx';
import {
  comesWithOf,
  offerOf,
  readinessOf,
  type CharacterPreview,
} from './settings-model.ts';
import {characterFileTypes} from './settings.ts';
import type {SettingsPage} from './store.ts';

type Adding = Extract<SettingsPage, {kind: 'add'}>;

export function AddPage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: Adding;
}) {
  const {session} = ctx;
  const {preview} = page;
  const cancel = (
    <button
      type="button"
      className="button-large"
      onClick={() => {
        session.goTo(page.from);
      }}
    >
      Cancel
    </button>
  );

  if (preview.status === 'refused') {
    return (
      <>
        <div className="preview-top">
          <PageHeader
            art={<Tile icon="doc" tint="gray" size="page" />}
            title={page.fileName}
          />
        </div>
        <p className="page-problem" role="alert">
          {preview.message}
        </p>
        <div className="actions">
          <FileButton
            className="button-large button-default"
            accept={characterFileTypes}
            onChoose={file => {
              void session.chooseCharacterFile(file);
            }}
          >
            Choose Another File
          </FileButton>
          {cancel}
        </div>
      </>
    );
  }

  const offer = offerOf(preview);

  return (
    <>
      <div className="preview-top preview-her">
        <PageHeader
          art={
            <Pictures value={() => page.picture}>
              <Face id={preview.id} name={preview.displayName} size="preview" />
            </Pictures>
          }
          title={preview.displayName}
          subtitle={`Version ${preview.version} · ${page.fileName}`}
        />
        {preview.about === undefined ? null : (
          <p className="preview-about">{preview.about}</p>
        )}
      </div>
      <ComesWith ctx={ctx} preview={preview} />
      {preview.world === undefined ? null : <LivesIn world={preview.world} />}
      <Readiness ctx={ctx} />
      <div className="preview-end">
        {offer.line === undefined ? null : (
          <p className="page-note">
            {offer.line}
            {offer.link === undefined ? null : (
              <>
                {' '}
                <button
                  type="button"
                  className="status-link"
                  onClick={() => {
                    session.goTo({kind: 'character', characterId: preview.id});
                  }}
                >
                  {offer.link}
                </button>
              </>
            )}
          </p>
        )}
        <div className="actions">
          {offer.button === undefined ? null : (
            <button
              type="button"
              className="button-large button-default"
              onClick={() => {
                void session.addCharacter();
              }}
            >
              {offer.button}
            </button>
          )}
          {cancel}
        </div>
        {page.problem === undefined ? null : (
          <p className="page-problem" role="alert">
            {page.problem}
          </p>
        )}
      </div>
    </>
  );
}

/** What she comes with: a chip for each feature, and a plain line for what this app does not have. */
function ComesWith({
  ctx,
  preview,
}: {
  readonly ctx: Ctx;
  readonly preview: CharacterPreview;
}) {
  const {chips, lacking} = comesWithOf(ctx.settings, preview.comesWith);

  return chips.length === 0 && lacking === undefined ? null : (
    <section className="group chips-group">
      <h3 className="group-title">She Comes With</h3>
      <div className="chips">
        {chips.map(chip => (
          <span className="chip" key={chip.id}>
            <Tile icon={chip.icon} tint={chip.tint} size="chip" />
            {chip.name}
          </span>
        ))}
      </div>
      {lacking === undefined ? null : <p className="group-footer">{lacking}</p>}
    </section>
  );
}

/**
 * Where she would live: her world, with how it stands, its places as tiles
 * with how many there are, and its plugins likewise, with what they may
 * do, and the titles of what is known about it with how many there are;
 * for a world that is not here, what her file names, and why she would
 * live in none under it.
 */
function LivesIn({world}: {readonly world: WorldPreview}) {
  const {name, standing, places, plugins, lore, note} = worldOffered(world);

  return (
    <>
      <Group title="She Lives In" footer={note}>
        <Cell>
          <SolidTile icon="globe" tint="teal" size={30} />
          <Label name={name} />
          {standing === undefined ? null : (
            <span className="ui-badge ui-badge-good">{standing}</span>
          )}
        </Cell>
        {places === undefined ? null : (
          <Tiles tiles={places.tiles} count={places.count} />
        )}
        {plugins === undefined ? null : (
          <Tiles tiles={plugins.tiles} count={plugins.count} />
        )}
        {lore === undefined ? null : (
          <Cell>
            <SolidTile icon="book" tint="indigo" size={26} />
            <span className="label preview-titles">{lore.titles}</span>
            <span className="value">{lore.count}</span>
          </Cell>
        )}
      </Group>
      {plugins === undefined ? null : (
        <MayGroup title="Its Plugins May" lines={plugins.may} />
      )}
    </>
  );
}

/** A row of tiles, named together for a screen reader, with how many there are. */
function Tiles({
  tiles,
  count,
}: {
  readonly tiles: readonly {
    readonly name: string;
    readonly icon: string;
    readonly tint: string;
  }[];
  readonly count: string;
}) {
  return (
    <Cell>
      <span
        className="label preview-tiles"
        role="img"
        aria-label={tiles.map(tile => tile.name).join(', ')}
      >
        {tiles.map((tile, at) => (
          <SolidTile key={at} icon={tile.icon} tint={tile.tint} size={26} />
        ))}
      </span>
      <span className="value">{count}</span>
    </Cell>
  );
}

/** What she would find set up: the AI model, and each account set up once for everyone. */
function Readiness({ctx}: {readonly ctx: Ctx}) {
  const rows = readinessOf(ctx.settings);

  return rows.length === 0 ? null : (
    <Group footer="She thinks with your AI model. You can change what she comes with on her page.">
      {rows.map(row => (
        <Cell key={row.label}>
          <Label name={row.label} />
          <span className="value">{row.value}</span>
        </Cell>
      ))}
    </Group>
  );
}
