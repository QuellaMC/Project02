import {rowsOf, type ChatRow} from './chat-rows.ts';
import {Face, PersonFace} from './faces.tsx';
import type {Session} from './session.ts';
import {Icon} from './settings-controls.tsx';
import type {WebState} from './store.ts';
import {StatePill} from './thread.tsx';
import type {Clock} from './thread-layout.ts';

export function ChatList({
  state,
  session,
}: {
  readonly state: WebState;
  readonly session: Session;
}) {
  const {health} = state;
  const {locale, timeZone} = Intl.DateTimeFormat().resolvedOptions();
  const clock: Clock = {now: Date.now(), locale, timeZone};

  return (
    <aside className="chats" aria-label="Chats">
      <div className="chats-head">
        <h1 className="chats-title">Chats</h1>
      </div>
      {health === undefined ? null : health.characters.length === 0 ? (
        <p className="muted">No characters are installed.</p>
      ) : (
        <ul className="chats-list">
          {rowsOf(state, clock).map(row => (
            <li key={row.character.id}>
              <Row
                row={row}
                onOpen={() => {
                  void session.open(row.character.id);
                }}
              />
            </li>
          ))}
        </ul>
      )}
      {health?.packages.diagnostics.map((diagnostic, problem) => (
        <p className="muted small" key={problem}>
          {diagnostic.path}: {diagnostic.message}
        </p>
      ))}
      {health === undefined ? null : (
        <div className="chats-foot">
          <PersonFace name={health.userDisplayName} size="chat" />
          <span className="chats-foot-name">{health.userDisplayName}</span>
          <button
            type="button"
            className="ui-btn ui-btn-m ui-btn-tinted"
            onClick={() => {
              void session.openSettings({kind: 'you'});
            }}
          >
            Settings
          </button>
        </div>
      )}
    </aside>
  );
}

function Row({
  row,
  onOpen,
}: {
  readonly row: ChatRow;
  readonly onOpen: () => void;
}) {
  const {character, line} = row;

  return (
    <button
      type="button"
      className="chat-row"
      aria-current={row.open ? 'true' : undefined}
      onClick={onOpen}
    >
      <Face id={character.id} name={character.displayName} size="list" />
      <span className="chat-row-words">
        <span className="chat-row-top">
          <span className="chat-row-name">{character.displayName}</span>
          {row.time === undefined ? null : (
            <span
              className={`chat-row-time${row.fresh ? ' chat-row-time-new' : ''}`}
            >
              {row.time}
            </span>
          )}
        </span>
        <span className="chat-row-line">
          {line.kind === 'state' ? (
            <StatePill character={character} asking={line.asking} />
          ) : (
            <span className="chat-row-text" lang={line.lang}>
              {line.text}
            </span>
          )}
          {row.muted ? (
            <span className="chat-muted" role="img" aria-label="Muted">
              <Icon name="bellslash" size={14} weight={2} />
            </span>
          ) : null}
          {row.count === 0 ? null : (
            <span
              className="chat-count"
              role="img"
              aria-label={`${String(row.count)} unread`}
            >
              {row.count}
            </span>
          )}
          {row.dot ? (
            <span className="chat-dot" role="img" aria-label="Unread" />
          ) : null}
        </span>
      </span>
    </button>
  );
}
