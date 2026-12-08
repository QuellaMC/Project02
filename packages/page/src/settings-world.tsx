/**
 * Her world on her page, for a character whose package names one: where
 * she lives, a menu of the worlds here saved at the choice; where she is
 * right now and since when; and who else lives there. Where she is comes
 * from her world as last read; while she is in none, her page says why
 * under its header.
 */
import {worldShown} from './her-world.ts';
import {Cell, Face, Group, Label} from './settings-controls.tsx';
import {MenuRow, type Ctx} from './settings-fields.tsx';
import {menuChoices, valueNow} from './settings-model.ts';
import {characterTarget, fieldAt, hostRow, type OkView} from './settings.ts';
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

  const value = valueNow(ctx.settings, row, field);
  const language = ctx.state.health?.characters.find(
    held => held.id === characterId,
  )?.language;
  const {locale, timeZone} = Intl.DateTimeFormat().resolvedOptions();
  const clock: Clock = {now: Date.now(), locale, timeZone};
  const {now, others} = worldShown(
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
          void ctx.session.choose(row, chosen);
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
    </Group>
  );
}
