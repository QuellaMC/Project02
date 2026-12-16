import {useRef, useState, useSyncExternalStore} from 'react';
import {flushSync} from 'react-dom';

import {ChatInfo} from './chat-info.tsx';
import {ChatList} from './chat-list.tsx';
import {notificationsOn} from './chats.ts';
import {Bottom} from './dock-view.tsx';
import {Pictures} from './faces.tsx';
import {picturesIn} from './portraits.ts';
import type {Session} from './session.ts';
import {SettingsWindow} from './settings-window.tsx';
import {onlyCharacterOn, type WebState} from './store.ts';
import {ThreadPane} from './thread.tsx';
import {Welcome} from './welcome.tsx';

export function App({session}: {readonly session: Session}) {
  const state = useSyncExternalStore(session.subscribe, session.getState);
  const {settings} = state;

  return (
    <Pictures value={picturesIn(state)}>
      {settings === undefined ? (
        <Chat state={state} session={session} />
      ) : (
        // The window and the welcome take the whole page; the chat waits behind.
        <>
          <header className="banners">
            <ConnectionBanners state={state} />
          </header>
          {settings.screen.kind === 'welcome' ? (
            <Welcome
              state={state}
              settings={settings}
              step={settings.screen.step}
              session={session}
            />
          ) : (
            <SettingsWindow
              state={state}
              settings={settings}
              page={settings.screen.page}
              session={session}
            />
          )}
        </>
      )}
    </Pictures>
  );
}

/** Why the page's address will never work, and where to go instead: said by every surface of the page. */
export function AddressRefused({message}: {readonly message: string}) {
  return (
    <>
      {message} This address does not work: open the one{' '}
      <code>project02 serve</code> printed, or open the app again.
    </>
  );
}

function ConnectionBanners({state}: {readonly state: WebState}) {
  const {connection} = state;

  return (
    <>
      {connection.status === 'refused' ? (
        <p className="banner banner-refused" role="alert">
          <AddressRefused message={connection.message} />
        </p>
      ) : null}
      {connection.status === 'connecting' ? (
        <p className="banner muted">Connecting…</p>
      ) : null}
    </>
  );
}

function Chat({
  state,
  session,
}: {
  readonly state: WebState;
  readonly session: Session;
}) {
  const {health, thread} = state;
  // Not the store's: it stays open across chats, and goes with the settings window.
  const [info, setInfo] = useState(false);
  const who = useRef<HTMLButtonElement>(null);
  const configProblems =
    health?.config.diagnostics.filter(
      diagnostic => diagnostic.severity === 'error',
    ) ?? [];
  const character = health?.characters.find(
    summary => summary.id === thread?.characterId,
  );
  const shown = info ? character : undefined;

  return (
    <div className={`page${shown === undefined ? '' : ' page-info'}`}>
      <header className="banners">
        <ConnectionBanners state={state} />
        {configProblems.map((diagnostic, problem) => (
          // Two fields can fail the same way, so the banner names the
          // field: the message alone says what is wrong, not what to fix.
          <p className="banner banner-warning" key={problem}>
            {diagnostic.path === undefined
              ? diagnostic.message
              : `${diagnostic.path}: ${diagnostic.message}`}
          </p>
        ))}
      </header>
      <ChatList state={state} session={session} />
      <main className="main">
        {state.notices.map(notice => (
          <p className="notice" role="status" key={notice}>
            {notice}
          </p>
        ))}
        {thread === undefined ? (
          <p className="muted empty">
            {health !== undefined &&
            health.characters.length > 1 &&
            onlyCharacterOn(state) === undefined
              ? 'Pick a character.'
              : ''}
          </p>
        ) : (
          // Keyed by the thread: another character opens at its own end,
          // not where the last one was read.
          <ThreadPane
            key={thread.conversationId}
            state={state}
            thread={thread}
            session={session}
            info={shown !== undefined}
            who={who}
            onInfo={() => {
              setInfo(!info);
            }}
          />
        )}
        {/* Everything waiting is answered here, whichever character it
            belongs to and whichever surface raised it: a person who sees
            every chat answers for every character, and one raised for a
            character nobody is reading must not expire unseen. A pairing
            request is the home's, and waits among them. */}
        <Bottom state={state} session={session} />
      </main>
      {shown === undefined || thread === undefined ? null : (
        <ChatInfo
          character={shown}
          conversationId={thread.conversationId}
          notifications={notificationsOn(
            state.chats.get(thread.conversationId),
          )}
          session={session}
          onClose={() => {
            // Drawn first, so her name is there to take the focus.
            flushSync(() => {
              setInfo(false);
            });
            who.current?.focus();
          }}
        />
      )}
    </div>
  );
}
