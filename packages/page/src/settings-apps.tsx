/**
 * Her apps in the settings window, as the approved design draws them: the
 * Phone group on her page, an app's page, Get More Apps, and an app from a
 * file. Each draws what the daemon last said of her phone and of the App
 * Store's apps for her, as the rules of her apps work it out, and every
 * act goes to the session.
 */
import {useState, type ReactNode} from 'react';

import type {AppSignInBody} from '@project02/wire/contract';
import {
  appShownOf,
  appsFooter,
  hasPhone,
  herPhoneRow,
  replacesLine,
  storeRows,
  stripOf,
  type AccountRow,
  type SignInShown,
} from './her-apps.ts';
import {iconOf, tintOf} from './look.ts';
import {
  Cell,
  Chevron,
  FileButton,
  FilePreview,
  Group,
  Icon,
  Label,
  MayGroup,
  NameCard,
  RemoveAsked,
  SelectBox,
  SubHeader,
  Tile,
  TileStrip,
  WakeGroup,
} from './settings-controls.tsx';
import {FieldRow, type Ctx} from './settings-fields.tsx';
import {valueNow} from './settings-model.ts';
import {fieldAt, scriptFileTypes, type OkView} from './settings.ts';
import {characterName, type SettingsPage} from './store.ts';

type AppPageShown = Extract<SettingsPage, {kind: 'app'}>;

/**
 * Her Phone group, while her settings give her a phone: A Gift from You,
 * her phone's own field; an icon for each app on it but the App Store,
 * each opening its page, or why her phone could not be read; Get More
 * Apps; and where apps come from.
 */
export function HerApps({
  ctx,
  characterId,
  view,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
  readonly view: OkView;
}) {
  const {settings, session} = ctx;

  if (!hasPhone(view)) {
    return null;
  }

  const strip = stripOf(settings.phones.get(characterId));
  const ask = herPhoneRow(characterId, 'askToInstall');
  const field = fieldAt(view, ask.place);
  const mayAsk =
    field !== undefined && valueNow(settings, ask, field) === 'true';
  const gift = herPhoneRow(characterId, 'gift');
  const giftField = fieldAt(view, gift.place);

  return (
    <Group title="Phone" footer={appsFooter(mayAsk)}>
      {giftField === undefined ? null : (
        <FieldRow
          ctx={ctx}
          row={gift}
          field={giftField}
          leading={<Tile icon="phone" tint="gray" />}
        />
      )}
      {strip?.kind === 'unread' ? (
        <p className="panel-empty panel-problem">{strip.message}</p>
      ) : strip === undefined ? null : (
        <TileStrip
          tiles={strip.apps}
          onOpen={appId => {
            session.goTo({kind: 'app', characterId, appId});
          }}
        />
      )}
      <button
        type="button"
        className="cell cell-link"
        onClick={() => {
          session.goTo({kind: 'get-apps', characterId});
        }}
      >
        <span className="line line-plain">
          <Tile icon="plus" tint="blue" />
          <span className="label value-link">Get More Apps</span>
        </span>
      </button>
    </Group>
  );
}

/**
 * An app's page under hers: its tile and name, with whose phone it is on,
 * its version and where it came from; Update Available while the App
 * Store has a newer version; what it may do; Can Wake Her Up for an app
 * that says it wakes her; the person's account it uses, for one that uses
 * one by a key, or how it is signed in, for one that asks a model; and
 * Remove App for one her phone does not come with.
 */
export function AppPage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: AppPageShown;
}) {
  const {state, settings, session} = ctx;
  const {characterId} = page;
  const name = characterName(state, characterId);
  const shown = appShownOf(settings, {characterId, name}, page.appId);

  if (shown === undefined) {
    return null;
  }

  const {app} = shown;

  return (
    <>
      <SubHeader
        back={name}
        onBack={() => {
          session.goTo({kind: 'character', characterId});
        }}
        title={app.name}
        blurb={app.summary}
      />
      <NameCard
        icon={app.icon}
        tint={app.tint}
        name={app.name}
        line={shown.line}
      />
      {shown.update === undefined ? null : (
        <Group>
          <Cell kind="tall">
            <Tile icon="download" tint="blue" />
            <Label
              name="Update Available"
              detail={`Version ${shown.update}`}
              strong
            />
            <ActionButton
              className="button-small button-filled"
              label={`Update ${app.name}`}
              act={() => session.giveApp(characterId, app.id)}
            >
              Update
            </ActionButton>
          </Cell>
        </Group>
      )}
      <MayGroup title="It May" lines={app.itMay} />
      {shown.wake === undefined ? null : (
        <WakeGroup
          on={app.mayWake}
          footer={shown.wake}
          onToggle={() => {
            void session.letAppWake(characterId, app.id, !app.mayWake);
          }}
        />
      )}
      {shown.account === undefined ? null : (
        <AccountGroup ctx={ctx} account={shown.account} />
      )}
      {shown.signIn === undefined ? null : (
        <SignInGroup ctx={ctx} page={page} signIn={shown.signIn} />
      )}
      {shown.removable ? (
        <RemoveAsked
          label="Remove App…"
          name={app.name}
          leaves={`${name}'s phone`}
          removing={page.removing}
          onAsk={() => {
            session.goTo({...page, removing: {}});
          }}
          onRemove={() => {
            void session.removeApp(characterId, app.id);
          }}
          onCancel={() => {
            session.goTo({kind: 'app', characterId, appId: app.id});
          }}
        />
      ) : null}
    </>
  );
}

/**
 * The person's account an app uses: its name with a chevron once its key
 * is set, else Set Up, either opening the account's page; and under it,
 * that what she does in the app uses the account.
 */
function AccountGroup({
  ctx,
  account,
}: {
  readonly ctx: Ctx;
  readonly account: AccountRow;
}) {
  const open = () => {
    ctx.session.goTo(account.opens);
  };

  return (
    <Group footer={account.line}>
      <Cell kind="switch">
        <Label name="Account" />
        {account.hasKey ? (
          <button type="button" className="drill" onClick={open}>
            {account.name}
            <Chevron />
          </button>
        ) : (
          <button type="button" className="button-setup" onClick={open}>
            Set Up
          </button>
        )}
      </Cell>
    </Group>
  );
}

/**
 * How an app that asks a model is signed in, as the design draws it:
 * Signed In With, Not Signed In or a connection of the person's it can
 * sign in with now, and, while it is signed in, the model it asks, each
 * saved at the choice; and under them, what that means.
 */
function SignInGroup({
  ctx,
  page,
  signIn,
}: {
  readonly ctx: Ctx;
  readonly page: AppPageShown;
  readonly signIn: SignInShown;
}) {
  const {characterId, appId} = page;
  const {signedIn} = signIn;
  const [connection, chooseConnection] = useChoice(signedIn?.connection ?? '');
  const [model, chooseModel] = useChoice(signedIn?.model ?? '');
  const signInWith = (body: AppSignInBody): Promise<boolean> =>
    ctx.session.signInApp(characterId, appId, body);

  return (
    <Group footer={signIn.line}>
      <Cell kind="field">
        <label htmlFor="sign-in-connection" className="field-label">
          Signed In With
        </label>
        <SelectBox
          id="sign-in-connection"
          value={connection}
          options={signIn.connections}
          none="Not Signed In"
          onChoose={value => {
            const chosen = signIn.connections.find(
              offered => offered.value === value,
            );

            chooseConnection(
              chosen?.value ?? '',
              signInWith(
                chosen === undefined ? {} : {connection: chosen.value},
              ),
            );
          }}
        />
      </Cell>
      {signedIn === undefined ? null : (
        <Cell kind="field">
          <label htmlFor="sign-in-model" className="field-label">
            Model
          </label>
          <SelectBox
            id="sign-in-model"
            value={model}
            options={signedIn.models}
            onChoose={value => {
              if (value !== undefined) {
                chooseModel(
                  value,
                  signInWith({connection: signedIn.connection, model: value}),
                );
              }
            }}
          />
        </Cell>
      )}
    </Group>
  );
}

/**
 * What a select of her phone's says while the choice made in it is on its
 * way: the choice, until her phone says other than it said when the
 * choice was made, or her phone did not keep it; then what her phone
 * says, `shown`. So the select never goes back through what it said
 * before.
 */
function useChoice(
  shown: string,
): readonly [string, (chosen: string, kept: Promise<boolean>) => void] {
  const [choice, setChoice] = useState<{
    readonly over: string;
    readonly chosen: string;
  }>();

  if (choice !== undefined && choice.over !== shown) {
    setChoice(undefined);
  }

  return [
    choice?.chosen ?? shown,
    (chosen, kept) => {
      setChoice({over: shown, chosen});
      void kept.then(taken => {
        if (!taken) {
          setChoice(undefined);
        }
      });
    },
  ];
}

/**
 * Get More Apps: the App Store's apps for her, which a search narrows by
 * their names and summaries, each row ending in Get, Update or Installed,
 * or the daemon's sentence in their place when they could not be read;
 * then an app from a file, which nobody read.
 */
export function GetAppsPage({
  ctx,
  characterId,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
}) {
  const {state, settings, session} = ctx;
  const [search, setSearch] = useState('');
  const store = settings.catalogs.get(characterId);

  return (
    <>
      <SubHeader
        back={characterName(state, characterId)}
        onBack={() => {
          session.goTo({kind: 'character', characterId});
        }}
        title="Get More Apps"
      />
      <span className="search">
        <Icon name="magnifier" size={16} weight={2} className="search-glass" />
        <input
          type="search"
          className="input search-input"
          aria-label="Search Apps"
          placeholder="Search Apps"
          value={search}
          onChange={event => {
            setSearch(event.currentTarget.value);
          }}
        />
      </span>
      {store === undefined ? null : store.status === 'ok' ? (
        <StoreRows
          ctx={ctx}
          characterId={characterId}
          rows={storeRows(store.apps, search)}
          search={search}
        />
      ) : (
        <p className="page-problem">{store.message}</p>
      )}
      <Group>
        <FileButton
          className="cell cell-link"
          accept={scriptFileTypes}
          onChoose={file => {
            void session.chooseAppFile(characterId, file);
          }}
        >
          <span className="line line-plain line-plain-tall">
            <Tile icon="doc" tint="blue" />
            <Label
              name="From a File"
              detail="An app someone shared with you"
              strong
            />
            <Chevron />
          </span>
        </FileButton>
      </Group>
    </>
  );
}

/** The App Store's apps the search finds: each its tile, its name and summary, and Get, Update or Installed; or that none matches. */
function StoreRows({
  ctx,
  characterId,
  rows,
  search,
}: {
  readonly ctx: Ctx;
  readonly characterId: string;
  readonly rows: ReturnType<typeof storeRows>;
  readonly search: string;
}) {
  if (rows.length === 0) {
    return search.trim() === '' ? null : (
      <p className="page-note">Nothing matches “{search.trim()}”.</p>
    );
  }

  return (
    <Group title="Reviewed by Project02">
      {rows.map(({app, end}) => (
        <Cell kind="tall" key={app.id}>
          <Tile icon={iconOf(app.icon)} tint={tintOf(app.tint)} />
          <Label name={app.name} detail={app.summary} />
          {end === 'Installed' ? (
            <span className="value">Installed</span>
          ) : (
            <ActionButton
              className="button-small button-blue"
              label={`${end} ${app.name}`}
              act={() => ctx.session.giveApp(characterId, app.id)}
            >
              {end}
            </ActionButton>
          )}
        </Cell>
      ))}
    </Group>
  );
}

/** A button that rests while what it asked for is on its way. */
function ActionButton({
  className,
  label,
  act,
  children,
}: {
  readonly className: string;
  readonly label: string;
  readonly act: () => Promise<void>;
  readonly children: ReactNode;
}) {
  const [acting, setActing] = useState(false);
  const click = async () => {
    setActing(true);
    await act();
    setActing(false);
  };

  return (
    <button
      type="button"
      className={className}
      aria-label={label}
      disabled={acting}
      onClick={() => {
        void click();
      }}
    >
      {children}
    </button>
  );
}

/**
 * An app's file the person chose for her: what the app is and may do,
 * the version on her phone it replaces, and that nobody read it, as the
 * daemon previews it; or why the file holds no app. Add gives it to her
 * and opens its page; Cancel goes back to Get More Apps.
 */
export function AppFilePage({
  ctx,
  page,
}: {
  readonly ctx: Ctx;
  readonly page: Extract<SettingsPage, {kind: 'app-file'}>;
}) {
  const {session} = ctx;
  const {characterId, preview} = page;

  return (
    <FilePreview
      what="app"
      fileName={page.fileName}
      preview={preview}
      note={preview.status === 'ok' ? replacesLine(preview) : undefined}
      add="Add"
      problem={page.problem}
      onAdd={() => {
        void session.addAppFile();
      }}
      onChoose={file => {
        void session.chooseAppFile(characterId, file);
      }}
      onCancel={() => {
        session.goTo({kind: 'get-apps', characterId});
      }}
    />
  );
}
