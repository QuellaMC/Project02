/**
 * A card over her world's window, drawn alike for a thing and for a place
 * the person would remove: the cross that closes it, its tile and its name
 * with her own words under it, what it says of what it shows, what the
 * daemon refused or why it failed, and its buttons; the wide button that
 * asks to remove something, which a place's page ends with too; and how
 * the window draws a name and the daemon's sentence. It holds no rule:
 * what it shows comes from the window's store, and what the person does
 * goes to the session.
 */
import type {WorldPlace} from '@project02/wire/contract';
import {Icon, SolidTile} from './settings-controls.tsx';
import type {Drawn} from './thread-layout.ts';
import {
  drawnWords,
  goesWith,
  toRemove,
  toRemovePlace,
  type HerWorld,
  type Sheet,
  type ThingCard,
} from './world.ts';
import type {WorldSession} from './world-session.ts';

/**
 * A thing's card: its tile and its name, her own words for it under it; its
 * note, when it has one, hers under it past a hairline; its facts; and the
 * one button, Remove from her world, which asks again in place before it
 * removes, and says above it why it could not.
 */
export function ThingSheet({
  world,
  card,
  sheet,
  language,
  session,
}: {
  readonly world: HerWorld;
  readonly card: ThingCard;
  readonly sheet: Extract<Sheet, {readonly kind: 'thing'}>;
  readonly language: string | undefined;
  readonly session: WorldSession;
}) {
  const {thing, name, note, facts} = card;

  return (
    <div
      className="ui-sheet"
      role="dialog"
      aria-modal="true"
      aria-label={name.text}
    >
      <CardHead sending={sheet.sending} onClose={session.closeSheet} />
      <CardTop icon={thing.icon} tint={thing.tint} name={name} />
      {note === undefined ? null : (
        <div className="ui-card world-note">
          <p lang={note.lang}>{note.text}</p>
          {note.translation === undefined ? null : (
            <p className="world-note-hers" lang={note.translation.lang}>
              {note.translation.text}
            </p>
          )}
        </div>
      )}
      <div className="ui-card world-facts">
        {facts.map(fact => (
          <div key={fact.label} className="ui-row world-fact">
            <span>{fact.label}</span>
            <Words className="world-fact-value" drawn={fact.value} />
          </div>
        ))}
      </div>
      <Problem problem={sheet.problem} />
      {sheet.confirming ? (
        <CancelOrRemove
          sending={sheet.sending}
          ready={toRemove(sheet) !== undefined}
          onCancel={session.keep}
          onRemove={session.remove}
        />
      ) : (
        <RemoveFrom
          className="world-sheet-end"
          world={world}
          language={language}
          onClick={session.remove}
        />
      )}
    </div>
  );
}

/**
 * Whether to remove a place: its tile and its name, her own words for it
 * under it; what goes with it, when anything is in it; and Cancel beside
 * Remove, which says above them why it could not.
 */
export function PlaceSheet({
  place,
  sheet,
  language,
  session,
}: {
  readonly place: WorldPlace;
  readonly sheet: Extract<Sheet, {readonly kind: 'place'}>;
  readonly language: string | undefined;
  readonly session: WorldSession;
}) {
  const name = drawnWords(place.name, language);
  const goes = goesWith(place);

  return (
    <div
      className="ui-sheet"
      role="dialog"
      aria-modal="true"
      aria-label={name.text}
    >
      <CardHead sending={sheet.sending} onClose={session.closeSheet} />
      <CardTop icon={place.icon} tint={place.tint} name={name} />
      {goes === undefined ? null : <p className="world-goes">{goes}</p>}
      <Problem problem={sheet.problem} />
      <CancelOrRemove
        sending={sheet.sending}
        ready={toRemovePlace(sheet) !== undefined}
        onCancel={session.closeSheet}
        onRemove={session.removePlace}
      />
    </div>
  );
}

/** The wide red button that asks to remove something from her world, named by her world's name. */
export function RemoveFrom({
  className,
  world,
  language,
  onClick,
}: {
  readonly className: string;
  readonly world: HerWorld;
  readonly language: string | undefined;
  readonly onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={`ui-btn ui-btn-wide ui-btn-card ui-btn-danger ${className}`}
      onClick={onClick}
    >
      <span className="ui-label">
        {'Remove from '}
        <Words drawn={drawnWords(world.name, language)} />
      </span>
    </button>
  );
}

/** A name or a note on one line, as the person reads it, marked with her language when it is in hers. */
export function Words({
  drawn,
  className,
}: {
  readonly drawn: Drawn;
  readonly className?: string;
}) {
  return (
    <span className={className} lang={drawn.lang}>
      {drawn.text}
    </span>
  );
}

/** Her own words under the person's form of them, a size smaller in the secondary colour, where there are both. */
export function Hers({drawn}: {readonly drawn: Drawn}) {
  return drawn.translation === undefined ? null : (
    <p className="world-hers" lang={drawn.translation.lang}>
      {drawn.translation.text}
    </p>
  );
}

/** What the daemon refused, or why it failed, in its own sentence, above the sheet's button. */
export function Problem({problem}: {readonly problem: string | undefined}) {
  return problem === undefined ? null : (
    <p className="world-problem" role="alert">
      {problem}
    </p>
  );
}

/** The head of a card: its grabber, and the cross that closes it, kept while what it asks of the daemon is on its way. */
function CardHead({
  sending,
  onClose,
}: {
  readonly sending: boolean;
  readonly onClose: () => void;
}) {
  return (
    <div className="ui-sheet-head">
      <span className="ui-grabber" aria-hidden="true" />
      <span />
      <span />
      <button
        type="button"
        className="ui-round"
        aria-label="Close"
        autoFocus
        disabled={sending}
        onClick={onClose}
      >
        <Icon name="cross" size={16} weight={2.1} />
      </button>
    </div>
  );
}

/** The top of a card: a tile and a name, her own words for it under it. */
function CardTop({
  icon,
  tint,
  name,
}: {
  readonly icon: string;
  readonly tint: string;
  readonly name: Drawn;
}) {
  return (
    <div className="world-thing-top">
      <SolidTile icon={icon} tint={tint} size={56} />
      <div className="world-head-words">
        <h2 className="world-thing-name" lang={name.lang}>
          {name.text}
        </h2>
        <Hers drawn={name} />
      </div>
    </div>
  );
}

/** Cancel beside Remove at the foot of a card, Remove pressed once `ready`. */
function CancelOrRemove({
  sending,
  ready,
  onCancel,
  onRemove,
}: {
  readonly sending: boolean;
  readonly ready: boolean;
  readonly onCancel: () => void;
  readonly onRemove: () => void;
}) {
  return (
    <div className="world-sheet-end world-confirm">
      <button
        type="button"
        className="ui-btn ui-btn-card"
        disabled={sending}
        onClick={onCancel}
      >
        <span className="ui-label">Cancel</span>
      </button>
      <button
        type="button"
        className="ui-btn ui-btn-filled ui-btn-danger"
        disabled={!ready}
        onClick={onRemove}
      >
        <span className="ui-label">Remove</span>
      </button>
    </div>
  );
}
