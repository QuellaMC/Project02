/**
 * The settings window's own controls, each drawn as the approved design
 * draws it: icons and tiles, avatars, the switch, the boxes a value is
 * typed or pasted into, the segmented control, pills, a select, and the
 * cards and rows they sit in; what her apps and her world's plugins draw
 * alike; and the icons, solid tiles, faces and the way back that her
 * windows draw too. They hold no rule: what each shows comes from the
 * settings model, or a window's, and each reports a change through the
 * props it is given.
 */
import {
  createContext,
  useContext,
  useId,
  useRef,
  useState,
  type ReactNode,
} from 'react';

import {
  avatarColor,
  iconOf,
  iconPath,
  initialOf,
  tintOf,
  type IconName,
  type Tint,
} from './look.ts';
import type {Option} from './settings-model.ts';
import {scriptFileTypes, unreadWarning, type Script} from './settings.ts';

/** An icon of the page's set; `filled`, a closed one drawn solid, as one too small for its outline to read. */
export function Icon({
  name,
  size,
  weight = 1.9,
  filled = false,
  className,
}: {
  readonly name: IconName;
  readonly size: number;
  readonly weight?: number;
  readonly filled?: boolean;
  readonly className?: string;
}) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill={filled ? 'currentColor' : 'none'}
      stroke="currentColor"
      strokeWidth={weight}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={className}
    >
      <path d={iconPath(name)} />
    </svg>
  );
}

/** A tile's icon at each size a tile is drawn: its size, and its stroke, finer on a large tile. */
const tileGlyphs = {
  side: {size: 15, weight: 1.9},
  row: {size: 17, weight: 1.9},
  note: {size: 15, weight: 1.9},
  chip: {size: 15, weight: 1.9},
  app: {size: 24, weight: 1.7},
  page: {size: 27, weight: 1.7},
  welcome: {size: 30, weight: 1.7},
} as const;

/** An icon on its tint's tile, at a row's size, the sidebar's, an app's on her page or a page header's. */
export function Tile({
  icon,
  tint,
  size = 'row',
}: {
  readonly icon: IconName;
  readonly tint: Tint;
  readonly size?: keyof typeof tileGlyphs;
}) {
  const glyph = tileGlyphs[size];

  return (
    <span className={`tile tile-${size} tint-${tint}`} aria-hidden="true">
      <Icon name={icon} size={glyph.size} weight={glyph.weight} />
    </span>
  );
}

/** A solid tile's icon at each size a window draws one: its size, and its stroke, finer on a larger tile. */
const solidGlyphs = {
  22: {size: 13, weight: 2},
  24: {size: 15, weight: 1.9},
  26: {size: 16, weight: 1.9},
  28: {size: 16, weight: 1.9},
  30: {size: 18, weight: 1.8},
  40: {size: 22, weight: 1.7},
  44: {size: 24, weight: 1.7},
  56: {size: 30, weight: 1.7},
  68: {size: 36, weight: 1.6},
} as const;

/**
 * An icon white on its tint, at a size a window of hers draws a tile: an
 * app's on her phone, a place's or a thing's in her world, and her world's
 * and its places' in the preview of her file. An icon or a tint the page
 * does not know falls back to its plainest.
 */
export function SolidTile({
  icon,
  tint,
  size,
}: {
  readonly icon: string;
  readonly tint: string;
  readonly size: keyof typeof solidGlyphs;
}) {
  const glyph = solidGlyphs[size];

  return (
    <span
      className={`tile tile-solid ui-tile-${String(size)} tint-${tintOf(tint)}`}
      aria-hidden="true"
    >
      <Icon name={iconOf(icon)} size={glyph.size} weight={glyph.weight} />
    </span>
  );
}

/**
 * How a face finds her picture by her id, in the part of the page it is
 * drawn in: among the portraits its surface keeps, or in a file before she
 * is added. None, and her face is her initial.
 */
export const Pictures = createContext<
  (characterId: string) => string | undefined
>(() => undefined);

/**
 * A character's face, the same wherever she appears: her picture filling
 * its circle when there is one, else her initial on her colour. Her name
 * is always beside it, so a reader of the screen passes over it.
 */
export function Face({
  id,
  name,
  size,
}: {
  readonly id: string;
  readonly name: string;
  readonly size:
    | 'crowd'
    | 'bar'
    | 'side'
    | 'line'
    | 'row'
    | 'chat'
    | 'page'
    | 'welcome'
    | 'preview';
}) {
  const picture = useContext(Pictures)(id);

  return picture === undefined ? (
    <span
      className={`face face-${size}`}
      style={{background: avatarColor(id)}}
      aria-hidden="true"
    >
      {initialOf(name)}
    </span>
  ) : (
    <img
      className={`face face-${size}`}
      src={picture}
      alt=""
      draggable={false}
    />
  );
}

/** A person's initial on gray: the person themselves, or an account. */
export function PersonFace({
  name,
  size,
}: {
  readonly name: string;
  readonly size: 'you' | 'row' | 'page';
}) {
  return (
    <span className={`face face-${size} face-person`} aria-hidden="true">
      {initialOf(name)}
    </span>
  );
}

export function Chevron() {
  return (
    <svg
      viewBox="0 0 8 14"
      width="7"
      height="12"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="chevron"
    >
      <path d="M1.5 1.5L6.5 7L1.5 12.5" />
    </svg>
  );
}

/** The arrow from one word to the word it is put as. */
export function Arrow() {
  return (
    <svg
      viewBox="0 0 20 10"
      width="20"
      height="10"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="arrow"
    >
      <path d="M1 5h17M14 1l4 4-4 4" />
    </svg>
  );
}

/**
 * A button that opens the system's file chooser for one file of the types
 * it accepts, and hands over the file chosen; choosing the same file again
 * is news again.
 */
export function FileButton({
  className,
  accept,
  current = false,
  onChoose,
  children,
}: {
  readonly className: string;
  /** The file chooser's own list of types, as an input's `accept` says it. */
  readonly accept: string;
  readonly current?: boolean;
  readonly onChoose: (file: File) => void;
  readonly children: ReactNode;
}) {
  const input = useRef<HTMLInputElement>(null);

  return (
    <>
      <button
        type="button"
        className={className}
        aria-current={current ? 'page' : undefined}
        onClick={() => {
          input.current?.click();
        }}
      >
        {children}
      </button>
      <input
        ref={input}
        type="file"
        accept={accept}
        hidden
        onChange={event => {
          const file = event.currentTarget.files?.[0];

          event.currentTarget.value = '';

          if (file !== undefined) {
            onChoose(file);
          }
        }}
      />
    </>
  );
}

/** The way back in a window of hers: a round button, its chevron in the link's colour. */
export function RoundBack({
  label,
  onClick,
  className,
}: {
  readonly label: string;
  readonly onClick: () => void;
  /** Where the window places it. */
  readonly className?: string;
}) {
  return (
    <button
      type="button"
      className={`ui-round ui-round-link ui-round-back${className === undefined ? '' : ` ${className}`}`}
      aria-label={label}
      onClick={onClick}
    >
      <svg
        viewBox="0 0 10 18"
        width="9"
        height="16"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d="M8 2L2 9l6 7" />
      </svg>
    </button>
  );
}

export function BackButton({
  label,
  onClick,
}: {
  readonly label: string;
  readonly onClick: () => void;
}) {
  return (
    <button type="button" className="back" onClick={onClick}>
      <svg
        viewBox="0 0 10 18"
        width="9"
        height="16"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d="M8 2L2 9l6 7" />
      </svg>
      {label}
    </button>
  );
}

export function Switch({
  on,
  label,
  onToggle,
}: {
  readonly on: boolean;
  readonly label: string;
  readonly onToggle: () => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      className="switch"
      onClick={onToggle}
    >
      <span className="switch-track" aria-hidden="true">
        <span className="switch-knob" />
      </span>
    </button>
  );
}

/**
 * The green check in a box: for a moment after a change landed, keyed by
 * that change so the next one shows it again, or steady while a key is
 * stored.
 */
export function Check({
  steady = false,
  select = false,
}: {
  readonly steady?: boolean;
  readonly select?: boolean;
}) {
  return (
    <Icon
      name="check"
      size={15}
      weight={2.4}
      className={`box-check${steady ? '' : ' box-check-fading'}${select ? ' box-check-select' : ''}`}
    />
  );
}

/** A page's header: its tile or avatar, its title, and a line under it. */
export function PageHeader({
  art,
  title,
  subtitle,
  aside,
}: {
  readonly art: ReactNode;
  readonly title: string;
  readonly subtitle?: ReactNode;
  readonly aside?: ReactNode;
}) {
  return (
    <header className="page-header">
      {art}
      <div className="page-heading">
        <h2 className="page-title">{title}</h2>
        {subtitle === undefined ? null : (
          <p className="page-subtitle">{subtitle}</p>
        )}
      </div>
      {aside}
    </header>
  );
}

/** A sub-page's header: the way back, its title, in `lang` when it is known, and a line under it. */
export function SubHeader({
  back,
  onBack,
  title,
  lang,
  blurb,
}: {
  readonly back: string;
  readonly onBack: () => void;
  readonly title: string;
  readonly lang?: string | undefined;
  readonly blurb?: string;
}) {
  return (
    <header className="sub-header">
      <BackButton label={back} onClick={onBack} />
      <h2 className="page-title" lang={lang}>
        {title}
      </h2>
      {blurb === undefined ? null : <p className="page-subtitle">{blurb}</p>}
    </header>
  );
}

/** A group of rows: a title over a card, what the daemon said of the card's one value under it, and a footer under that. */
export function Group({
  title,
  titleId,
  footer,
  problems,
  children,
}: {
  readonly title?: string;
  readonly titleId?: string;
  readonly footer?: ReactNode;
  readonly problems?: readonly string[];
  readonly children: ReactNode;
}) {
  return (
    <section className="group">
      {title === undefined ? null : (
        <h3 className="group-title" id={titleId}>
          {title}
        </h3>
      )}
      <div className="panel">{children}</div>
      <Problems problems={problems} />
      {footer === undefined || footer === '' ? null : (
        <p className="group-footer">{footer}</p>
      )}
    </section>
  );
}

/** What the daemon said at a row, under it. */
export function Problems({
  problems,
}: {
  readonly problems: readonly string[] | undefined;
}) {
  return (
    <>
      {(problems ?? []).map(problem => (
        <p className="cell-problem" role="alert" key={problem}>
          {problem}
        </p>
      ))}
    </>
  );
}

/**
 * A row of a card. `field` lays a label beside a box, wrapping it under
 * the label when the window is narrow; `tall` holds a second line.
 */
export function Cell({
  kind = 'plain',
  problems,
  children,
}: {
  readonly kind?:
    'plain' | 'field' | 'switch' | 'tall' | 'person' | 'note' | 'pair';
  readonly problems?: readonly string[];
  readonly children: ReactNode;
}) {
  return (
    <div className="cell">
      <div className={`line line-${kind}`}>{children}</div>
      <Problems problems={problems} />
    </div>
  );
}

/** What something may do, a line each beside a shield, under `title`: an app's It May, and what a world's plugins may. */
export function MayGroup({
  title,
  lines,
}: {
  readonly title: string;
  readonly lines: readonly string[];
}) {
  return (
    <Group title={title}>
      {lines.map(line => (
        <Cell kind="note" key={line}>
          <Tile icon="shield" tint="gray" size="note" />
          <span className="label">{line}</span>
        </Cell>
      ))}
    </Group>
  );
}

/** Icons four to a row, each named under it and opening its page: her apps in her Phone group, and her world's plugins in its World group. None draws nothing. */
export function TileStrip({
  tiles,
  onOpen,
}: {
  readonly tiles: readonly {
    readonly id: string;
    readonly name: string;
    readonly icon: string;
    readonly tint: string;
  }[];
  readonly onOpen: (id: string) => void;
}) {
  return tiles.length === 0 ? null : (
    <div className="strip">
      {tiles.map(tile => (
        <button
          key={tile.id}
          type="button"
          className="strip-tile"
          onClick={() => {
            onOpen(tile.id);
          }}
        >
          <Tile icon={iconOf(tile.icon)} tint={tintOf(tile.tint)} size="app" />
          <span className="strip-name">{tile.name}</span>
        </button>
      ))}
    </div>
  );
}

/** The card atop the page of an app or a plugin of hers: its tile and name, and under it where it is, its version and where it came from. */
export function NameCard({
  icon,
  tint,
  name,
  line,
}: {
  readonly icon: string;
  readonly tint: string;
  readonly name: string;
  readonly line: string;
}) {
  return (
    <Group footer={line}>
      <Cell>
        <Tile icon={iconOf(icon)} tint={tintOf(tint)} />
        <Label name={name} />
      </Cell>
    </Group>
  );
}

/** Can Wake Her Up, on the page of an app or a plugin of hers that says it wakes her, and under it what that does, when there is something to say. */
export function WakeGroup({
  on,
  footer,
  onToggle,
}: {
  readonly on: boolean;
  readonly footer?: string | undefined;
  readonly onToggle: () => void;
}) {
  return (
    <Group footer={footer}>
      <Cell kind="switch">
        <Label name="Can Wake Her Up" />
        <Switch on={on} label="Can Wake Her Up" onToggle={onToggle} />
      </Cell>
    </Group>
  );
}

/**
 * `label`, at the bottom of the page of an app or a plugin the person
 * added, which asks first, as removing a character does: while
 * `removing`, it says that `name` leaves `leaves` with everything it kept,
 * the focus on Cancel, and in the daemon's words why it was not removed
 * when it was not.
 */
export function RemoveAsked({
  label,
  name,
  leaves,
  removing,
  onAsk,
  onRemove,
  onCancel,
}: {
  readonly label: string;
  readonly name: string;
  readonly leaves: string;
  readonly removing: {readonly problem?: string} | undefined;
  readonly onAsk: () => void;
  readonly onRemove: () => void;
  readonly onCancel: () => void;
}) {
  const id = useId();

  if (removing === undefined) {
    return (
      <button type="button" className="button-danger" onClick={onAsk}>
        {label}
      </button>
    );
  }

  return (
    <div
      role="alertdialog"
      aria-labelledby={`${id}-title`}
      aria-describedby={`${id}-text`}
      className="confirm"
    >
      <div className="confirm-words">
        <span id={`${id}-title`} className="confirm-title">
          Remove {name}?
        </span>
        <span id={`${id}-text`} className="page-note">
          It leaves {leaves}, and everything it kept is deleted with it.
        </span>
      </div>
      <div className="confirm-buttons">
        <button
          type="button"
          className="button-pill button-destructive"
          onClick={onRemove}
        >
          Remove
        </button>
        <button
          type="button"
          className="button-pill"
          autoFocus
          onClick={onCancel}
        >
          Cancel
        </button>
      </div>
      {removing.problem === undefined ? null : (
        <p className="page-problem" role="alert">
          {removing.problem}
        </p>
      )}
    </div>
  );
}

/**
 * The file of an app or a plugin the person chose for her, `what`, as the
 * daemon previews it, under the way `back` when there is one: what it is
 * and may do, a `note` when there is more to say of it, the warning that
 * nobody read it, then `add` and Cancel, and what the daemon said when
 * adding it did not land; or why the file holds none, with Choose Another
 * File and Cancel.
 */
export function FilePreview({
  what,
  fileName,
  preview,
  back,
  note,
  add,
  problem,
  onAdd,
  onChoose,
  onCancel,
}: {
  readonly what: Script;
  readonly fileName: string;
  readonly preview:
    | {
        readonly status: 'ok';
        readonly name: string;
        readonly summary: string;
        readonly version: string;
        readonly icon: string;
        readonly tint: string;
        readonly itMay: readonly string[];
      }
    | {readonly status: 'refused' | 'failed'; readonly message: string};
  readonly back?: ReactNode;
  readonly note?: string | undefined;
  readonly add: string;
  readonly problem: string | undefined;
  readonly onAdd: () => void;
  readonly onChoose: (file: File) => void;
  readonly onCancel: () => void;
}) {
  const cancel = (
    <button type="button" className="button-large" onClick={onCancel}>
      Cancel
    </button>
  );

  if (preview.status !== 'ok') {
    return (
      <>
        <div className="preview-top">
          {back}
          <PageHeader
            art={<Tile icon="doc" tint="gray" size="page" />}
            title={fileName}
          />
        </div>
        <p className="page-problem" role="alert">
          {preview.message}
        </p>
        <div className="actions">
          <FileButton
            className="button-large button-default"
            accept={scriptFileTypes}
            onChoose={onChoose}
          >
            Choose Another File
          </FileButton>
          {cancel}
        </div>
      </>
    );
  }

  return (
    <>
      <div className="preview-top">
        {back}
        <PageHeader
          art={
            <Tile
              icon={iconOf(preview.icon)}
              tint={tintOf(preview.tint)}
              size="page"
            />
          }
          title={preview.name}
          subtitle={`Version ${preview.version} · ${fileName}`}
        />
        <p className="preview-about">{preview.summary}</p>
      </div>
      <MayGroup title="It May" lines={preview.itMay} />
      {note === undefined ? null : <p className="page-note">{note}</p>}
      <p className="file-warning">{unreadWarning(what)}</p>
      <div className="preview-end">
        <div className="actions">
          <button
            type="button"
            className="button-large button-default"
            onClick={onAdd}
          >
            {add}
          </button>
          {cancel}
        </div>
        {problem === undefined ? null : (
          <p className="page-problem" role="alert">
            {problem}
          </p>
        )}
      </div>
    </>
  );
}

/** A row that opens something: the whole row is the button, its value and a chevron at its end. */
export function LinkCell({
  onClick,
  value,
  tone = 'plain',
  tall = false,
  children,
}: {
  readonly onClick: () => void;
  readonly value?: string;
  readonly tone?: 'link' | 'plain' | 'problem';
  /** A row whose label has a second line. */
  readonly tall?: boolean;
  readonly children: ReactNode;
}) {
  return (
    <button type="button" className="cell cell-link" onClick={onClick}>
      <span className={`line line-plain${tall ? ' line-plain-tall' : ''}`}>
        {children}
        {value === undefined ? null : (
          <span className={`value value-${tone}`}>{value}</span>
        )}
        <Chevron />
      </span>
    </button>
  );
}

/** A row's name, with a second line under it when it has one; `strong`, the name of a row that offers to do something. */
export function Label({
  name,
  detail,
  strong = false,
}: {
  readonly name: string;
  readonly detail?: string;
  readonly strong?: boolean;
}) {
  return detail === undefined ? (
    <span className={strong ? 'label label-strong' : 'label'}>{name}</span>
  ) : (
    <span className="label label-two">
      <span className={strong ? 'label-strong' : undefined}>{name}</span>
      <span className="detail">{detail}</span>
    </span>
  );
}

/**
 * A text box. It saves when the person presses Return or leaves it, which
 * `onCommit` is told; `check` shows once a change of it landed. `focused`
 * takes the focus as it appears, for a box the person just asked for. A
 * box no label names is called `label` to a reader of the screen; `lang`
 * is the language of what is typed in it, when it is known; and it takes
 * `limit` characters at most.
 */
export function TextBox({
  id,
  label,
  lang,
  limit,
  value,
  placeholder,
  numeric = false,
  focused = false,
  check,
  onChange,
  onCommit,
}: {
  readonly id?: string;
  readonly label?: string;
  readonly lang?: string;
  readonly limit?: number;
  readonly value: string;
  readonly placeholder?: string;
  readonly numeric?: boolean;
  readonly focused?: boolean;
  readonly check?: number;
  readonly onChange: (text: string) => void;
  readonly onCommit: () => void;
}) {
  return (
    <span className="box">
      <input
        id={id}
        type="text"
        className={`input${numeric ? ' input-numeric' : ''}`}
        aria-label={label}
        lang={lang}
        maxLength={limit}
        value={value}
        placeholder={placeholder}
        inputMode={numeric ? 'numeric' : undefined}
        autoComplete="off"
        autoFocus={focused}
        onChange={event => {
          onChange(event.currentTarget.value);
        }}
        onBlur={onCommit}
        onKeyDown={event => {
          if (event.key === 'Enter') {
            event.currentTarget.blur();
          }
        }}
      />
      {check === undefined ? null : <Check key={check} />}
    </span>
  );
}

/**
 * A box of several lines, which is its card, named by `labelledBy`. It
 * saves when the person leaves it, which `onCommit` is told, since Return
 * starts a new line; `check` shows once a change of it landed; and it
 * takes `limit` characters at most.
 */
export function TextLines({
  labelledBy,
  value,
  limit,
  check,
  onChange,
  onCommit,
}: {
  readonly labelledBy: string;
  readonly value: string;
  readonly limit: number;
  readonly check?: number;
  readonly onChange: (text: string) => void;
  readonly onCommit: () => void;
}) {
  return (
    <span className="lines-field">
      <textarea
        className="lines-input"
        aria-labelledby={labelledBy}
        value={value}
        maxLength={limit}
        onChange={event => {
          onChange(event.currentTarget.value);
        }}
        onBlur={onCommit}
      />
      {check === undefined ? null : <Check key={check} />}
    </span>
  );
}

/**
 * A key box is always empty: a stored key shows as dots and keeps its
 * check, and one pasted in goes when the person presses Return or leaves
 * the box, the tab keeping no copy. While the box of a stored key is in
 * use and empty, `remove` puts a button in the check's place that takes
 * the key away, one saved a moment ago as much as any other; a key taken
 * away shows the passing check of a change that landed.
 */
export function KeyBox({
  id,
  text,
  stored,
  placeholder,
  check,
  remove,
  onChange,
  onCommit,
}: {
  readonly id: string;
  readonly text: string;
  readonly stored: boolean;
  readonly placeholder: (focused: boolean) => string;
  readonly check?: number;
  readonly remove?: {readonly label: string; readonly onClick: () => void};
  readonly onChange: (text: string) => void;
  readonly onCommit: () => void;
}) {
  const [focused, setFocused] = useState(false);

  return (
    <span
      className="box"
      onFocus={() => {
        setFocused(true);
      }}
      onBlur={event => {
        // The box is in use while its input or its button holds the focus.
        if (!event.currentTarget.contains(event.relatedTarget)) {
          setFocused(false);
        }
      }}
    >
      <input
        id={id}
        type="password"
        className="input"
        value={text}
        placeholder={placeholder(focused)}
        autoComplete="off"
        onChange={event => {
          onChange(event.currentTarget.value);
        }}
        onBlur={onCommit}
        onKeyDown={event => {
          if (event.key === 'Enter') {
            event.currentTarget.blur();
          }
        }}
      />
      {text !== '' ? null : !stored ? (
        check === undefined ? null : (
          <Check key={check} />
        )
      ) : !focused ? (
        <Check steady />
      ) : remove === undefined ? null : (
        <button
          type="button"
          className="box-remove"
          aria-label={remove.label}
          onClick={remove.onClick}
        >
          <Icon name="cross" size={11} weight={2.6} />
        </button>
      )}
    </span>
  );
}

/**
 * A select; it saves at the choice. `none`, when given, is its first
 * entry, which chooses nothing; `other`, when given, its last, which
 * chooses nothing listed and is told so.
 */
export function SelectBox({
  id,
  value,
  options,
  none,
  other,
  check,
  onChoose,
}: {
  readonly id: string;
  readonly value: string | undefined;
  readonly options: readonly Option[];
  readonly none?: string;
  readonly other?: {readonly label: string; readonly onChoose: () => void};
  readonly check?: number;
  readonly onChoose: (value: string | undefined) => void;
}) {
  return (
    <span className="box">
      <select
        id={id}
        className="input select"
        value={value ?? ''}
        onChange={event => {
          const select = event.currentTarget;

          // Known by its place, so no value of the field is taken for it.
          if (
            other !== undefined &&
            select.selectedIndex === select.options.length - 1
          ) {
            other.onChoose();

            return;
          }

          onChoose(select.value === '' ? undefined : select.value);
        }}
      >
        {none === undefined ? null : <option value="">{none}</option>}
        {options.map(option => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
        {other === undefined ? null : (
          <option value={other.label}>{other.label}</option>
        )}
      </select>
      {check === undefined ? null : <Check key={check} select />}
      <Icon name="updown" size={14} weight={2} className="box-updown" />
    </span>
  );
}

/** A segmented control: each value a segment, the chosen one raised; it saves at the click. */
export function Segmented({
  labelledBy,
  value,
  options,
  onChoose,
}: {
  readonly labelledBy: string;
  readonly value: string | undefined;
  readonly options: readonly Option[];
  readonly onChoose: (value: string) => void;
}) {
  return (
    <div role="radiogroup" aria-labelledby={labelledBy} className="segmented">
      {options.map(option => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          className="segment"
          onClick={() => {
            onChoose(option.value);
          }}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** A row of pills, the chosen one filled; it saves at the click. */
export function Pills({
  labelledBy,
  value,
  options,
  onChoose,
}: {
  readonly labelledBy: string;
  readonly value: string | undefined;
  readonly options: readonly Option[];
  readonly onChoose: (value: string) => void;
}) {
  return (
    <div role="radiogroup" aria-labelledby={labelledBy} className="pills">
      {options.map(option => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          className="choice"
          onClick={() => {
            onChoose(option.value);
          }}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
