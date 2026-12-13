/**
 * Her needs in the settings window: the row on her page that opens them,
 * and her Needs page, with its switch, how each need stands right now and
 * how quickly each grows for her. What each shows comes from the daemon's
 * last word on her needs; the switch and a speed go at the click.
 */
import {iconOf, tintOf} from './look.ts';
import {needsShown, type HerNeeds} from './needs.ts';
import {
  Cell,
  Face,
  Group,
  Label,
  LinkCell,
  SelectBox,
  SubHeader,
  Switch,
  Tile,
} from './settings-controls.tsx';
import type {Ctx} from './settings-fields.tsx';
import type {Clock} from './thread-layout.ts';

/** Her needs on her page, last in Mind & Body, for a character who has them: whether they are on, opening her Needs page. */
export function HerNeedsRow({
  ctx,
  characterId,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
}) {
  const needs = ctx.settings.needs.get(characterId);

  return needs?.status === 'ok' ? (
    <LinkCell
      value={needs.on ? 'On' : 'Off'}
      onClick={() => {
        ctx.session.goTo({kind: 'needs', characterId});
      }}
    >
      <Tile icon="pulse" tint="pink" />
      <Label name="Needs" />
    </LinkCell>
  ) : null;
}

/**
 * Her Needs page: back to her, and under its title what her needs are;
 * the switch; Right Now, where she is and what she is doing, and while her
 * needs are on, each need's bar and word; and while they are on, What She
 * Is Like, each need's speed in a menu. A read that did not give her needs
 * says why in their place.
 */
export function NeedsPage({
  ctx,
  characterId,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
}) {
  const character = ctx.state.health?.characters.find(
    held => held.id === characterId,
  );
  const needs = ctx.settings.needs.get(characterId);

  if (character === undefined) {
    return null;
  }

  return (
    <>
      <SubHeader
        back={character.displayName}
        onBack={() => {
          ctx.session.goTo({kind: 'character', characterId});
        }}
        title="Needs"
        blurb="She gets hungry, tired and bored, and wants company."
      />
      {needs === undefined ? null : needs.status === 'ok' ? (
        <NeedsCards
          ctx={ctx}
          characterId={characterId}
          needs={needs}
          language={character.language}
        />
      ) : (
        <p className="page-problem">{needs.message}</p>
      )}
    </>
  );
}

function NeedsCards({
  ctx,
  characterId,
  needs,
  language,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
  readonly needs: HerNeeds;
  readonly language: string | undefined;
}) {
  const {session} = ctx;
  const {locale, timeZone} = Intl.DateTimeFormat().resolvedOptions();
  const clock: Clock = {now: Date.now(), locale, timeZone};
  const shown = needsShown(needs, clock, language);
  const {on, herNow} = shown;

  return (
    <>
      <Group>
        <Cell kind="switch">
          <Tile icon="pulse" tint="pink" />
          <Label name="Needs" />
          <Switch
            on={on}
            label="Needs"
            onToggle={() => {
              void session.switchNeeds(characterId, !on);
            }}
          />
        </Cell>
      </Group>
      <Group title="Right Now">
        <Cell>
          <Face id={herNow.id} name={herNow.name} size="row" />
          <span className="label">
            {herNow.where.map((part, at) => (
              <span key={at} lang={part.lang}>
                {part.text}
              </span>
            ))}
          </span>
          <span className="value">{herNow.since}</span>
        </Cell>
        {on
          ? shown.needs.map(need => (
              <Cell key={need.id}>
                <Tile icon={iconOf(need.icon)} tint={tintOf(need.tint)} />
                <Label name={need.name} />
                <span
                  className="need-bar"
                  role="meter"
                  aria-label={need.name}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={need.strength}
                  aria-valuetext={need.word}
                >
                  <span
                    className={`need-fill tint-${tintOf(need.tint)}`}
                    style={{width: `${String(need.strength)}%`}}
                  />
                  {shown.breaks.map(at => (
                    <span
                      key={at}
                      className="need-break"
                      style={{left: `${String(at)}%`}}
                    />
                  ))}
                </span>
                <span
                  className={need.felt ? 'need-word need-felt' : 'need-word'}
                  aria-hidden="true"
                >
                  {need.word}
                </span>
              </Cell>
            ))
          : null}
      </Group>
      {on ? (
        <Group title="What She Is Like">
          {shown.needs.map(need => (
            <Cell key={need.id} kind="field">
              <label htmlFor={`needs-${need.id}`} className="field-label">
                <Tile icon={iconOf(need.icon)} tint={tintOf(need.tint)} />
                <span>{need.grows}</span>
              </label>
              <SelectBox
                id={`needs-${need.id}`}
                value={need.speed}
                options={shown.speeds}
                onChoose={speed => {
                  if (speed !== undefined) {
                    void session.setNeedSpeed(characterId, need.id, speed);
                  }
                }}
              />
            </Cell>
          ))}
        </Group>
      ) : null}
    </>
  );
}
