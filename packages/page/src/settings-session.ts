/**
 * The settings verbs a page calls, over the tab's one client: every view
 * and every outcome passes through the settings rules, and the page reads
 * the store. Browser-only like session.ts; the browser suite is its cover.
 */
import type {
  AppSignInBody,
  ChatgptOutcome,
  ConfigChangeOutcome,
  ConfigTarget,
  ConfigView,
  GatewayEvent,
  JsonValue,
  NeedsOutcome,
} from '@project02/wire/contract';
import type {GatewayClient} from '@project02/wire/client';
import {
  appFileAdded,
  appFilePreviewed,
  appGiven,
  appRemoveEnded,
  appsCharacterOf,
  catalogCharacterOf,
  catalogRead,
  herPhoneRead,
} from './her-apps.ts';
import {
  herWorldRead,
  pluginFileAdded,
  pluginFilePreviewed,
  pluginRemoveEnded,
  worldCharacterOf,
} from './her-world.ts';
import {
  needsAgain,
  needsChanged,
  needsCharacterOf,
  needsRead,
  type NeedsChange,
} from './needs.ts';
import {welcomeKey} from './settings-model.ts';
import {
  advancedSet,
  changeEnded,
  changeSent,
  characterAddEnded,
  characterFileRefusal,
  characterPreviewed,
  characterRemoveEnded,
  characterTarget,
  clickedText,
  conflictMet,
  editLetGo,
  editToSend,
  fieldAt,
  fieldEdited,
  home,
  operationFor,
  rowKey,
  scriptFileRefusal,
  settingsClosed,
  settingsOpened,
  targetKey,
  unreadableFile,
  viewOf,
  viewsRead,
  welcomeOpened,
  welcomeStepped,
  windowPage,
  type Row,
  type Script,
} from './settings.ts';
import {
  noticeSpent,
  noticed,
  type SettingsPage,
  type WebState,
} from './store.ts';
import {problem} from './surface.ts';

export type SettingsVerbs = {
  readonly openSettings: (page: SettingsPage) => Promise<void>;
  /** Another page of the window that is open. */
  readonly goTo: (page: SettingsPage) => void;
  readonly closeSettings: () => void;
  readonly edit: (row: Row, text: string) => void;
  /** Sends what is typed in a box, when it changed. */
  readonly save: (row: Row) => Promise<void>;
  /** A switch, a choice or a select: the value goes at the click; none unsets it. */
  readonly choose: (row: Row, value: JsonValue | undefined) => Promise<void>;
  /**
   * A change worked out from what the row holds when its turn comes, for a
   * value that is a list of things: two asked for together each start
   * from what the one before left, so neither undoes the other.
   */
  readonly amend: (
    row: Row,
    next: (held: JsonValue | undefined) => JsonValue | undefined,
  ) => Promise<void>;
  readonly setAdvanced: (on: boolean) => void;
  /** The welcome's Continue: what its step holds is saved, and the next step opens once it landed. */
  readonly welcomeNext: () => Promise<void>;
  readonly welcomeBack: () => void;
  /** Start Chatting: the welcome gives way to the chat. */
  readonly finishWelcome: () => void;
  /**
   * A character file the person chose: read as it is, unless it is too
   * large to be one, and shown as the daemon previews it.
   */
  readonly chooseCharacterFile: (file: File) => Promise<void>;
  /** Adds the character the preview shows, sending her file again for the daemon to judge afresh. */
  readonly addCharacter: () => Promise<void>;
  /** Removes a character a person added; her chats and memories stay. */
  readonly removeCharacter: (characterId: string) => Promise<void>;
  /** Gives her an app of the App Store, by Get or Update: the person's own act, which asks nobody. */
  readonly giveApp: (characterId: string, appId: string) => Promise<void>;
  /**
   * An app's file the person chose for her: read as it is, unless it is
   * too large to be one, and shown as the daemon previews it.
   */
  readonly chooseAppFile: (characterId: string, file: File) => Promise<void>;
  /** Adds the app the offer shows, sending its file again for the daemon to judge afresh. */
  readonly addAppFile: () => Promise<void>;
  /** Removes an app of hers, with what it kept. */
  readonly removeApp: (characterId: string, appId: string) => Promise<void>;
  /** The person's say on whether an app of hers may wake her. */
  readonly letAppWake: (
    characterId: string,
    appId: string,
    allowed: boolean,
  ) => Promise<void>;
  /** The person's say on how an app of hers that asks a model is signed in: whether her phone kept it. */
  readonly signInApp: (
    characterId: string,
    appId: string,
    signIn: AppSignInBody,
  ) => Promise<boolean>;
  /**
   * A plugin's file the person chose for her world: read as it is, unless
   * it is too large to be one, and shown as the daemon previews it.
   */
  readonly choosePluginFile: (characterId: string, file: File) => Promise<void>;
  /** Adds the plugin the offer shows to her world, sending its file again for the daemon to judge afresh. */
  readonly addPluginFile: () => Promise<void>;
  /** Removes a plugin the person added to her world, with what it kept. */
  readonly removePlugin: (
    characterId: string,
    pluginId: string,
  ) => Promise<void>;
  /** The person's say on whether a plugin of her world may wake her. */
  readonly letPluginWake: (
    characterId: string,
    pluginId: string,
    allowed: boolean,
  ) => Promise<void>;
  /** Starts signing the home in to a ChatGPT plan: health says the code to approve, and moves on once it is. */
  readonly startChatgptSignIn: () => Promise<void>;
  /** Calls off the wait for the person to approve the code. */
  readonly cancelChatgptSignIn: () => Promise<void>;
  /** Signs the home out of its ChatGPT plan: its tokens leave the home. */
  readonly signOutOfChatgpt: () => Promise<void>;
  /** The person's switch for her needs. */
  readonly switchNeeds: (characterId: string, on: boolean) => Promise<void>;
  /** The speed the person chose for one of her needs, by the ids of the need and of the speed. */
  readonly setNeedSpeed: (
    characterId: string,
    needId: string,
    speed: string,
  ) => Promise<void>;
};

/** An address that can never work has no settings to change. */
export const noSettingsVerbs: SettingsVerbs = {
  openSettings: () => Promise.resolve(),
  goTo: () => undefined,
  closeSettings: () => undefined,
  edit: () => undefined,
  save: () => Promise.resolve(),
  choose: () => Promise.resolve(),
  amend: () => Promise.resolve(),
  setAdvanced: () => undefined,
  welcomeNext: () => Promise.resolve(),
  welcomeBack: () => undefined,
  finishWelcome: () => undefined,
  chooseCharacterFile: () => Promise.resolve(),
  addCharacter: () => Promise.resolve(),
  removeCharacter: () => Promise.resolve(),
  giveApp: () => Promise.resolve(),
  chooseAppFile: () => Promise.resolve(),
  addAppFile: () => Promise.resolve(),
  removeApp: () => Promise.resolve(),
  letAppWake: () => Promise.resolve(),
  signInApp: () => Promise.resolve(false),
  choosePluginFile: () => Promise.resolve(),
  addPluginFile: () => Promise.resolve(),
  removePlugin: () => Promise.resolve(),
  letPluginWake: () => Promise.resolve(),
  startChatgptSignIn: () => Promise.resolve(),
  cancelChatgptSignIn: () => Promise.resolve(),
  signOutOfChatgpt: () => Promise.resolve(),
  switchNeeds: () => Promise.resolve(),
  setNeedSpeed: () => Promise.resolve(),
};

const advancedKey = 'project02.advanced';

/** The window's Advanced switch as this browser remembers it; off when it keeps nothing. */
export function rememberedAdvanced(): boolean {
  try {
    return localStorage.getItem(advancedKey) === 'true';
  } catch {
    return false;
  }
}

function remember(advanced: boolean): void {
  try {
    localStorage.setItem(advancedKey, String(advanced));
  } catch {
    // A browser that keeps nothing forgets the switch with the tab.
  }
}

/** A call nothing answered, said as a write that failed is. */
function unanswered(error: unknown) {
  return {status: 'failed', message: problem(error)} as const;
}

/** The name row the welcome's first step saves; its second saves the key of the service chosen. */
const nameRow: Row = {
  target: home,
  place: {kind: 'host', name: 'userDisplayName'},
};

/** A read of every view, numbered as it began. */
type Read = {
  readonly mine: number;
  readonly views: ReadonlyMap<string, ConfigView>;
};

/** What the settings verbs need of the tab: its client and its one value. */
type Tab = {
  readonly client: GatewayClient;
  readonly getState: () => WebState;
  readonly apply: (reduce: (state: WebState) => WebState) => void;
};

/** A chosen file's bytes as they are, or why the page does not send it: too large for what it is to hold, or unreadable. */
async function bytesOf(
  file: File,
  refusalBySize: (size: number) => string | undefined,
): Promise<
  {readonly bytes: Uint8Array<ArrayBuffer>} | {readonly refused: string}
> {
  const tooLarge = refusalBySize(file.size);

  if (tooLarge !== undefined) {
    return {refused: tooLarge};
  }

  try {
    return {bytes: new Uint8Array(await file.arrayBuffer())};
  } catch {
    return {refused: unreadableFile};
  }
}

/** A chosen file's text as it is, or why the page does not send it: too large for what it is to hold, unreadable, or not text. */
async function textOf(
  file: File,
  refusalBySize: (size: number) => string | undefined,
): Promise<{readonly text: string} | {readonly refused: string}> {
  const read = await bytesOf(file, refusalBySize);

  if ('refused' in read) {
    return read;
  }

  try {
    return {text: new TextDecoder('utf-8', {fatal: true}).decode(read.bytes)};
  } catch {
    return {refused: unreadableFile};
  }
}

/**
 * The files of `what` the person chooses, one after another, each for a
 * character: each read as it is and shown as the daemon previews it, or,
 * in the preview's place, why the page did not send it, too large to be
 * one or not text. Files are numbered as they are chosen, and what is said
 * of one is shown only while it is the one last chosen.
 */
function scriptFiles<Preview>(
  apply: Tab['apply'],
  what: Script,
  daemon: {
    readonly preview: (characterId: string, text: string) => Promise<Preview>;
    readonly refused: (message: string) => Preview;
    readonly shown: (
      state: WebState,
      characterId: string,
      file: {readonly name: string; readonly text?: string},
      preview: Preview,
    ) => WebState;
  },
): (characterId: string, file: File) => Promise<void> {
  let chosen = 0;

  return async (characterId, file) => {
    const mine = (chosen += 1);
    const show = (reduce: (state: WebState) => WebState): void => {
      if (mine === chosen) {
        apply(reduce);
      }
    };

    apply(noticeSpent);

    const read = await textOf(file, size => scriptFileRefusal(what, size));

    if ('refused' in read) {
      show(current =>
        daemon.shown(
          current,
          characterId,
          {name: file.name},
          daemon.refused(read.refused),
        ),
      );

      return;
    }

    try {
      const preview = await daemon.preview(characterId, read.text);

      show(current =>
        daemon.shown(
          current,
          characterId,
          {name: file.name, text: read.text},
          preview,
        ),
      );
    } catch (error: unknown) {
      show(current => noticed(current, problem(error)));
    }
  };
}

/** Adding a character from a file, and removing one. */
function characterVerbs({
  client,
  getState,
  apply,
}: Tab): Pick<
  SettingsVerbs,
  'chooseCharacterFile' | 'addCharacter' | 'removeCharacter'
> {
  /** Files chosen, numbered as they are: only the newest one's preview is shown. */
  let chosen = 0;

  return {
    async chooseCharacterFile(file) {
      const mine = (chosen += 1);
      // What is said of a file is shown only while it is the one last chosen.
      const show = (reduce: (state: WebState) => WebState): void => {
        if (mine === chosen) {
          apply(reduce);
        }
      };

      apply(noticeSpent);

      const read = await bytesOf(file, characterFileRefusal);

      if ('refused' in read) {
        show(current =>
          characterPreviewed(
            current,
            {name: file.name},
            {status: 'refused', reason: 'invalid', message: read.refused},
          ),
        );

        return;
      }

      try {
        const preview = await client.previewCharacter(read.bytes);

        show(current =>
          characterPreviewed(
            current,
            {name: file.name, bytes: read.bytes},
            preview,
          ),
        );
      } catch (error: unknown) {
        show(current => noticed(current, problem(error)));
      }
    },
    async addCharacter() {
      const screen = getState().settings?.screen;
      const page = screen?.kind === 'window' ? screen.page : undefined;

      if (page?.kind !== 'add' || page.bytes === undefined) {
        return;
      }

      apply(noticeSpent);

      const outcome = await client.addCharacter(page.bytes).catch(unanswered);

      apply(current => characterAddEnded(current, page, outcome));
    },
    async removeCharacter(characterId) {
      apply(noticeSpent);

      const outcome = await client
        .removeCharacter(characterId)
        .catch(unanswered);

      apply(current => characterRemoveEnded(current, characterId, outcome));
    },
  };
}

/** What a page of the window reads of hers beside the views. */
type PageReads = {
  /** A page the window came to reads what it shows of hers. */
  readonly opened: (page: SettingsPage) => void;
  /** What the page open shows of hers read again, when what the stream says calls for it; with nothing said, whatever it shows. */
  readonly reread: (event?: GatewayEvent) => Promise<void>;
};

/** The tab's own apply, after which a page the window came to reads what it shows of hers; and every such read again. */
function pagesReading(
  tab: Tab,
  reads: readonly PageReads[],
): {readonly apply: Tab['apply']; readonly reread: PageReads['reread']} {
  return {
    apply: reduce => {
      const before = windowPage(tab.getState());

      tab.apply(reduce);

      const after = windowPage(tab.getState());

      if (after !== undefined && after !== before) {
        for (const read of reads) {
          read.opened(after);
        }
      }
    },
    reread: async event => {
      await Promise.all(reads.map(read => read.reread(event)));
    },
  };
}

/**
 * Her apps as the window's pages read them. Every page the window comes
 * to reads what it shows of them: her phone, for a page about her apps,
 * and the App Store's apps for her, for Get More Apps and an app's page;
 * and her phone again while health or her phone changes. Each kind of
 * read is numbered per character as it begins, and only her newest lands,
 * so one begun before her phone changed never shows it as it was.
 */
function herAppReads(tab: Tab): PageReads {
  const {client, getState} = tab;
  let reads = 0;
  const phones = new Map<string, number>();
  const catalogs = new Map<string, number>();
  const phone = async (characterId: string): Promise<void> => {
    const mine = (reads += 1);

    phones.set(characterId, mine);

    const outcome = await client.phone(characterId).catch(unanswered);

    if (phones.get(characterId) === mine) {
      tab.apply(current => herPhoneRead(current, characterId, outcome));
    }
  };
  const catalog = async (characterId: string): Promise<void> => {
    const mine = (reads += 1);

    catalogs.set(characterId, mine);

    const outcome = await client.phoneStore(characterId).catch(unanswered);

    if (catalogs.get(characterId) === mine) {
      tab.apply(current => catalogRead(current, characterId, outcome));
    }
  };

  return {
    opened: page => {
      const hers = appsCharacterOf(page);
      const shown = catalogCharacterOf(page);

      if (hers !== undefined) {
        void phone(hers);
      }

      if (shown !== undefined) {
        void catalog(shown);
      }
    },
    reread: async event => {
      const hers = appsCharacterOf(windowPage(getState()));

      if (
        hers !== undefined &&
        (event === undefined ||
          event.kind === 'health_changed' ||
          (event.kind === 'phone_changed' && event.characterId === hers))
      ) {
        await phone(hers);
      }
    },
  };
}

/**
 * Her needs as her page and her Needs page read them: when one opens, and
 * again while one is open whenever the stream says what calls for it. The
 * person's switch and speeds show at once, and what the daemon answers
 * lands as a read does; one it did not take is said, and her needs are
 * read again. Reads and answers are numbered per character as they begin,
 * and only her newest lands.
 */
function herNeedsReads(tab: Tab): PageReads & {
  readonly verbs: Pick<SettingsVerbs, 'switchNeeds' | 'setNeedSpeed'>;
} {
  const {client, getState, apply} = tab;
  let asks = 0;
  const newest = new Map<string, number>();
  /** An ask of her needs, numbered as it begins: whether it is still her newest. */
  const begun = (characterId: string): (() => boolean) => {
    const mine = (asks += 1);

    newest.set(characterId, mine);

    return () => newest.get(characterId) === mine;
  };
  const read = async (characterId: string): Promise<void> => {
    const newestYet = begun(characterId);
    const outcome = await client.needs(characterId).catch(unanswered);

    if (newestYet()) {
      apply(current => needsRead(current, characterId, outcome));
    }
  };
  const change = async (
    characterId: string,
    shown: NeedsChange,
    call: () => Promise<NeedsOutcome>,
  ): Promise<void> => {
    const newestYet = begun(characterId);

    apply(current => needsChanged(noticeSpent(current), characterId, shown));

    const outcome = await call().catch(unanswered);

    if (outcome.status !== 'ok') {
      apply(current => noticed(current, outcome.message));
      await read(characterId);
    } else if (newestYet()) {
      apply(current => needsRead(current, characterId, outcome));
    }
  };

  return {
    opened: page => {
      const hers = needsCharacterOf(page);

      if (hers !== undefined) {
        void read(hers);
      }
    },
    reread: async event => {
      const hers = needsCharacterOf(windowPage(getState()));

      if (
        hers !== undefined &&
        (event === undefined || needsAgain(hers, event))
      ) {
        await read(hers);
      }
    },
    verbs: {
      switchNeeds: (characterId, on) =>
        change(characterId, {on}, () => client.switchNeeds(characterId, on)),
      setNeedSpeed: (characterId, needId, speed) =>
        change(characterId, {need: needId, speed}, () =>
          client.setNeedSpeed(characterId, needId, speed),
        ),
    },
  };
}

/**
 * Her world as her page reads it: when it opens, and again while it is
 * open whenever a world changes or health does, as it does when she is
 * given another world to live in. Reads are numbered per character as they
 * begin, and only her newest lands.
 */
function herWorldReads(tab: Tab): PageReads {
  const {client, getState, apply} = tab;
  let reads = 0;
  const newest = new Map<string, number>();
  const read = async (characterId: string): Promise<void> => {
    const mine = (reads += 1);

    newest.set(characterId, mine);

    const outcome = await client.world(characterId).catch(unanswered);

    if (newest.get(characterId) === mine) {
      apply(current => herWorldRead(current, characterId, outcome));
    }
  };

  return {
    opened: page => {
      const hers = worldCharacterOf(page);

      if (hers !== undefined) {
        void read(hers);
      }
    },
    reread: async event => {
      const hers = worldCharacterOf(windowPage(getState()));

      if (
        hers !== undefined &&
        (event === undefined ||
          event.kind === 'world_changed' ||
          event.kind === 'health_changed')
      ) {
        await read(hers);
      }
    },
  };
}

/** Her apps: given from the App Store, added from a file, removed, let wake her or not, and signed in or out. */
function appVerbs({
  client,
  getState,
  apply,
}: Tab): Pick<
  SettingsVerbs,
  | 'giveApp'
  | 'chooseAppFile'
  | 'addAppFile'
  | 'removeApp'
  | 'letAppWake'
  | 'signInApp'
> {
  return {
    async giveApp(characterId, appId) {
      apply(noticeSpent);

      const outcome = await client
        .installApp(characterId, appId)
        .catch(unanswered);

      apply(current => appGiven(current, characterId, appId, outcome));
    },
    chooseAppFile: scriptFiles(apply, 'app', {
      preview: (characterId, text) => client.previewApp(characterId, text),
      refused: message =>
        ({status: 'refused', reason: 'not_an_app', message}) as const,
      shown: appFilePreviewed,
    }),
    async addAppFile() {
      const page = windowPage(getState());

      if (page?.kind !== 'app-file' || page.text === undefined) {
        return;
      }

      apply(noticeSpent);

      const outcome = await client
        .addApp(page.characterId, page.text)
        .catch(unanswered);

      apply(current => appFileAdded(current, page, outcome));
    },
    async removeApp(characterId, appId) {
      apply(noticeSpent);

      const outcome = await client
        .removeApp(characterId, appId)
        .catch(unanswered);

      apply(current => appRemoveEnded(current, characterId, appId, outcome));
    },
    async letAppWake(characterId, appId, allowed) {
      apply(noticeSpent);

      const outcome = await client
        .letAppWake(characterId, appId, allowed)
        .catch(unanswered);

      // Kept, the switch shows it once her phone is read again, which the
      // stream's word that her phone changed asks for.
      if (outcome.status !== 'ok') {
        apply(current => noticed(current, outcome.message));
      }
    },
    async signInApp(characterId, appId, signIn) {
      apply(noticeSpent);

      const outcome = await client
        .signInApp(characterId, appId, signIn)
        .catch(unanswered);

      // Kept, its page shows it once her phone is read again, which the
      // stream's word that her phone changed asks for.
      if (outcome.status !== 'ok') {
        apply(current => noticed(current, outcome.message));
      }

      return outcome.status === 'ok';
    },
  };
}

/** Her world's plugins: added from a file, removed, and let wake her or not. */
function worldVerbs({
  client,
  getState,
  apply,
}: Tab): Pick<
  SettingsVerbs,
  'choosePluginFile' | 'addPluginFile' | 'removePlugin' | 'letPluginWake'
> {
  return {
    choosePluginFile: scriptFiles(apply, 'plugin', {
      preview: (characterId, text) => client.previewPlugin(characterId, text),
      refused: message =>
        ({status: 'refused', reason: 'not_a_plugin', message}) as const,
      shown: pluginFilePreviewed,
    }),
    async addPluginFile() {
      const page = windowPage(getState());

      if (page?.kind !== 'plugin-file' || page.text === undefined) {
        return;
      }

      apply(noticeSpent);

      const outcome = await client
        .addPlugin(page.characterId, page.text)
        .catch(unanswered);

      apply(current => pluginFileAdded(current, page, outcome));
    },
    async removePlugin(characterId, pluginId) {
      apply(noticeSpent);

      const outcome = await client
        .removePlugin(characterId, pluginId)
        .catch(unanswered);

      apply(current =>
        pluginRemoveEnded(current, characterId, pluginId, outcome),
      );
    },
    async letPluginWake(characterId, pluginId, allowed) {
      apply(noticeSpent);

      const outcome = await client
        .letPluginWake(characterId, pluginId, allowed)
        .catch(unanswered);

      // Kept, the switch shows it once her world is read again, which the
      // stream's word that her world changed asks for.
      if (outcome.status !== 'ok') {
        apply(current => noticed(current, outcome.message));
      }
    },
  };
}

/**
 * The home's sign-in to a ChatGPT plan: started, its wait called off, and
 * signed out of. Health says the sign-in whenever it changes, and so how
 * each of these ended, a start OpenAI gave no code for among them; what
 * it cannot say is a notice: a sign-out that left the tokens in the home,
 * and a call nothing answered.
 */
function chatgptVerbs({
  client,
  apply,
}: Tab): Pick<
  SettingsVerbs,
  'startChatgptSignIn' | 'cancelChatgptSignIn' | 'signOutOfChatgpt'
> {
  const asked = async (
    verb: () => Promise<ChatgptOutcome>,
  ): Promise<ChatgptOutcome | undefined> => {
    apply(noticeSpent);

    try {
      return await verb();
    } catch (error: unknown) {
      apply(current => noticed(current, problem(error)));

      return undefined;
    }
  };

  return {
    async startChatgptSignIn() {
      await asked(() => client.startChatgptSignIn());
    },
    async cancelChatgptSignIn() {
      await asked(() => client.cancelChatgptSignIn());
    },
    async signOutOfChatgpt() {
      const outcome = await asked(() => client.signOutOfChatgpt());

      if (outcome?.status === 'failed') {
        apply(current => noticed(current, outcome.message));
      }
    },
  };
}

/**
 * The welcome's steps: Continue saves what its step holds, as a box is
 * saved, and the next step opens once it landed; Start Chatting closes it
 * as the window closes.
 */
function welcomeVerbs(
  {getState, apply}: Tab,
  save: SettingsVerbs['save'],
  close: () => void,
): Pick<SettingsVerbs, 'welcomeNext' | 'welcomeBack' | 'finishWelcome'> {
  return {
    async welcomeNext() {
      const settings = getState().settings;
      const screen = settings?.screen;

      if (
        settings === undefined ||
        screen?.kind !== 'welcome' ||
        screen.step === 3
      ) {
        return;
      }

      const row = screen.step === 1 ? nameRow : welcomeKey(settings)?.row;

      if (row !== undefined) {
        await save(row);

        // A step whose box the daemon refused stays, saying why at it.
        if (getState().settings?.problems.has(rowKey(row)) === true) {
          return;
        }
      }

      apply(current => welcomeStepped(current, screen.step === 1 ? 2 : 3));
    },
    welcomeBack() {
      const screen = getState().settings?.screen;

      if (screen?.kind === 'welcome' && screen.step > 1) {
        apply(current => welcomeStepped(current, screen.step === 3 ? 2 : 1));
      }
    },
    finishWelcome: close,
  };
}

export function createSettingsVerbs(tab: Tab): {
  readonly verbs: SettingsVerbs;
  /** Every `ready`: what is open reads again; the first one judges the welcome, once per tab. */
  readonly ready: () => Promise<void>;
  /**
   * What the stream says: health changes as config moves, on this tab or
   * another surface, and what is open reads its views again, with what is
   * typed kept; and what a page shows of hers is read again when what is
   * said calls for it.
   */
  readonly heard: (event: GatewayEvent) => Promise<void>;
} {
  const {client, getState} = tab;
  const herNeeds = herNeedsReads(tab);
  const hers = [herAppReads(tab), herNeeds, herWorldReads(tab)];
  const pages = pagesReading(tab, hers);
  const {apply} = pages;
  // The verbs move the window through the apply that reads what each page shows.
  const reading: Tab = {...tab, apply};
  /** Reads, numbered as they begin, and the newest whose views have landed. */
  let reads = 0;
  let landed = 0;
  /** Each change has a ticket of its own; its end is known by it. */
  let changes = 0;
  /** Changes go one at a time, each against the views the one before it left. */
  let queue: Promise<void> = Promise.resolve();
  let welcomeJudged = false;

  const queued = (work: () => Promise<void>): Promise<void> =>
    (queue = queue.then(work, work));

  /** Every view: the home's and each character's in the roster now. */
  const read = async (): Promise<Read | undefined> => {
    const mine = (reads += 1);
    const targets: readonly ConfigTarget[] = [
      home,
      ...(getState().health?.characters ?? []).map(character =>
        characterTarget(character.id),
      ),
    ];

    try {
      const views = await Promise.all(
        targets.map(
          async target =>
            [targetKey(target), await client.configView(target)] as const,
        ),
      );

      return {mine, views: new Map(views)};
    } catch (error: unknown) {
      if (mine === reads && getState().settings !== undefined) {
        apply(current => noticed(current, problem(error)));
      }

      return undefined;
    }
  };
  /**
   * Lands a read's views in one step with `alongside`. Views land in the
   * order their reads began: a read that settles after a later one's
   * views landed brings only `alongside`.
   */
  const land = (
    found: Read,
    alongside: (state: WebState) => WebState = state => state,
  ): void => {
    const lands = found.mine > landed;

    if (lands) {
      landed = found.mine;
    }

    apply(current =>
      lands ? viewsRead(alongside(current), found.views) : alongside(current),
    );
  };
  /** Whether `alongside` landed: a read that fails brings nothing, and is said. */
  const refresh = async (
    alongside?: (state: WebState) => WebState,
  ): Promise<boolean> => {
    const found = await read();

    if (found !== undefined) {
      land(found, alongside);
    }

    return found !== undefined;
  };
  const send = async (
    target: ConfigTarget,
    fingerprint: string,
    row: Row,
    value: JsonValue | undefined,
  ): Promise<ConfigChangeOutcome> => {
    try {
      return await client.applyConfigChange({
        target,
        expectedFingerprint: fingerprint,
        operation: operationFor(row.place, value),
      });
    } catch (error: unknown) {
      return unanswered(error);
    }
  };
  /**
   * One change, bound to the fingerprint its view handed out. Someone
   * else saving first reads every view again, and the change goes once
   * more while its row holds what it held. Applied, the answer lands with
   * views read after it, so a row goes from what was clicked or typed to
   * what is saved, never back through the value from before.
   */
  const change = async (
    row: Row,
    value: JsonValue | undefined,
  ): Promise<void> => {
    const settings = getState().settings;
    const view =
      settings === undefined ? undefined : viewOf(settings, row.target);

    if (view === undefined) {
      return;
    }

    const ticket = (changes += 1);

    apply(current => changeSent(noticeSpent(current), ticket, row));

    let outcome = await send(row.target, view.fingerprint, row, value);

    if (outcome.status === 'refused' && outcome.reason === 'conflict') {
      const found = await read();
      const now = found?.views.get(targetKey(row.target));

      if (found === undefined) {
        apply(current => changeEnded(current, ticket, outcome));

        return;
      }

      let met: ReturnType<typeof conflictMet> = {
        state: getState(),
        again: false,
      };

      land(found, current => {
        met = conflictMet(current, ticket, now);

        return met.state;
      });

      if (!met.again || now?.status !== 'ok') {
        return;
      }

      outcome = await send(row.target, now.fingerprint, row, value);
    }

    const ended = (current: WebState): WebState =>
      changeEnded(current, ticket, outcome);
    const moved =
      outcome.status === 'applied' ||
      (outcome.status === 'refused' && outcome.reason === 'conflict');

    if (!moved || !(await refresh(ended))) {
      apply(ended);
    }
  };
  /** A box's edit, sent when its turn comes and it still differs from what the box held. */
  const save = (row: Row): Promise<void> =>
    queued(async () => {
      const settings = getState().settings;
      const sent =
        settings === undefined ? undefined : editToSend(settings, row);

      if (sent === undefined) {
        apply(current => editLetGo(current, row));

        return;
      }

      await change(row, sent.value);
    });

  /**
   * Back to the chat, from the window or the welcome, once the saves
   * already asked for have gone: a box left by the very click that
   * closes is saved, not let go with what is typed.
   */
  const close = (): void => {
    const closed = () => {
      apply(current => settingsClosed(noticeSpent(current)));
    };

    void queue.then(closed, closed);
  };

  return {
    verbs: {
      async openSettings(page) {
        apply(current => settingsOpened(noticeSpent(current), page));
        await refresh();
      },
      goTo(page) {
        apply(current => settingsOpened(noticeSpent(current), page));
      },
      closeSettings: close,
      edit(row, text) {
        apply(current => fieldEdited(current, row, text));
      },
      save,
      choose(row, value) {
        apply(current => fieldEdited(current, row, clickedText(value)));

        return queued(() => change(row, value));
      },
      amend(row, next) {
        return queued(async () => {
          const settings = getState().settings;
          const view =
            settings === undefined ? undefined : viewOf(settings, row.target);
          const field =
            view === undefined ? undefined : fieldAt(view, row.place);

          if (field !== undefined) {
            await change(row, next(field.effective.value));
          }
        });
      },
      setAdvanced(on) {
        remember(on);
        apply(current => advancedSet(current, on));
      },
      ...welcomeVerbs(reading, save, close),
      ...characterVerbs(reading),
      ...appVerbs(reading),
      ...worldVerbs(reading),
      ...chatgptVerbs(reading),
      ...herNeeds.verbs,
    },
    async ready() {
      if (getState().settings !== undefined) {
        await Promise.all([refresh(), pages.reread()]);

        return;
      }

      // Judged once, on a view that was read: a reconnect must not bring
      // back a welcome the person left, and a read that failed is no
      // judgement, so the next ready tries again.
      if (welcomeJudged) {
        return;
      }

      const view = await client.configView(home).catch(() => undefined);

      if (view === undefined) {
        return;
      }

      welcomeJudged = true;
      apply(current => welcomeOpened(current, view));
    },
    async heard(event) {
      const views =
        event.kind === 'health_changed' && getState().settings !== undefined;

      await Promise.all([views ? refresh() : undefined, pages.reread(event)]);
    },
  };
}
