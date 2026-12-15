/**
 * Everything a tab shows, as one value, and every change to it as a pure
 * function of the previous value and one input: the daemon's snapshot, an
 * event, a history page, a send, a line's end, what a window of hers says
 * of itself. The session applies them and React reads the value; a
 * reducer that changes nothing returns the value it was given. Nothing
 * here touches the DOM, so the rules a page follows are tested in Node
 * with the rest of the suite.
 */
import type {
  Answer,
  AnswerOutcome,
  AppPreviewOutcome,
  CharacterPreviewOutcome,
  CharacterSummary,
  ConfigTarget,
  ConfigView,
  ConfirmationCancelReason,
  GatewayEvent,
  GatewayHealth,
  GatewayReady,
  HistoryOutcome,
  NeedsOutcome,
  OpenOutcome,
  PairingRequest,
  PairingSettleOutcome,
  PendingConfirmation,
  PhoneOutcome,
  PluginPreviewOutcome,
  RoleModelProvider,
  RunningTurn,
  RuntimeConfigSectionNamespace,
  StoreOutcome,
  SubmitOutcome,
  TurnStatus,
  VisibleMessageRole,
  WorldOutcome,
} from '@project02/wire/contract';
import type {HistoryPage} from '@project02/wire/client';
import {
  askArrived,
  askEnded,
  confirmationKey,
  dockCleared,
  pairingKey,
  sheWentOn,
  type Answered,
  type Asking,
} from './dock.ts';
import {noWindows, type HerWindows} from './her-windows.ts';
import {noPortraits, type Portraits} from './portraits.ts';

export type Connection =
  | {readonly status: 'connecting'}
  | {readonly status: 'live'}
  /** The address will never work: a dead token, a wrong protocol, no token. */
  | {readonly status: 'refused'; readonly message: string};

/** A surface's value, the chat's or a window of hers: how its connection stands moves the same way for each. */
type Connected = {readonly connection: Connection};

/**
 * A committed message as the page shows it, with when it was sent and the
 * id of the app it is in; a person's own is told by its role. Once the one
 * it went to read it, it says when: the person's, when her turn took it
 * in; hers, on her phone, when the person read it or a later one.
 */
export type Message = {
  readonly messageId: string;
  readonly role: VisibleMessageRole;
  readonly speakerName: string;
  /** The message as she read it or wrote it. */
  readonly text: string;
  /** The person's line as they wrote it, when she read it in her own language. */
  readonly written?: string;
  /** Her message in the person's language, when she speaks another. */
  readonly translation?: string;
  readonly sentAt: string;
  readonly readAt?: string;
  readonly app: string;
  readonly clientMessageId?: string;
};

/**
 * How far a line the log has not shown got: the page sent it and has no
 * answer yet, the daemon has it on her phone, or it did not reach her.
 */
export type LineState = 'sending' | 'delivered' | 'not_delivered';

/**
 * A line this tab sent that the log has not yet shown, whichever thread
 * it went to: the submission itself, so it can be sent again under its
 * own id without a thread being open, and outlive the tab's memory; and
 * how far it got.
 */
export type PendingLine = {
  readonly conversationId: string;
  readonly characterId: string;
  readonly text: string;
  readonly state: LineState;
};

/** The one open DM as its log shows it. */
export type Thread = {
  readonly characterId: string;
  readonly conversationId: string;
  /**
   * What was shown before the newest page this thread is waiting for:
   * still on screen, stitched to nothing that comes, until that page
   * replaces it. Its presence — empty or not — is what says a page is
   * replacing the thread, so what `messages` holds arrived after it was
   * asked for. Absent, the thread is simply what it has read.
   */
  readonly stale?: readonly Message[] | undefined;
  /** Chronological, unique by message id. */
  readonly messages: readonly Message[];
  /** The cursor while older messages exist. */
  readonly earlier?: string | undefined;
  /** Why the thread's last page could not be read; gone once one can be. */
  readonly unread?: string | undefined;
};

/**
 * A page of the settings window. A sub-page names the page it opens from,
 * which its Back button returns to and the sidebar marks.
 */
export type SettingsPage =
  | {readonly kind: 'you'}
  | {readonly kind: 'character'; readonly characterId: string}
  | {readonly kind: 'model'}
  /** A service a character can think with, from AI Model. */
  | {readonly kind: 'service'; readonly serviceId: RoleModelProvider}
  | {readonly kind: 'telegram'}
  /** A plugin's account, set up once for everyone. */
  | {readonly kind: 'connection'; readonly pluginId: string}
  /**
   * An account of the person's that her apps use, set up once for
   * everyone: from Connections, or from the page of an app of hers that
   * uses it, which its Back returns to.
   */
  | {
      readonly kind: 'account';
      readonly accountId: string;
      readonly from?: {readonly characterId: string; readonly appId: string};
    }
  | {readonly kind: 'advanced'}
  /** A plugin's own page for one character, from her page. */
  | {
      readonly kind: 'feature';
      readonly characterId: string;
      readonly pluginId: string;
    }
  /** A character's own AI model, from her page. */
  | {readonly kind: 'character-model'; readonly characterId: string}
  /** How her words are put into the person's language, from her page. */
  | {readonly kind: 'translation-notes'; readonly characterId: string}
  /** How her needs stand and how quickly each grows, from her page. */
  | {readonly kind: 'needs'; readonly characterId: string}
  /** What does the translating, from AI Model. */
  | {readonly kind: 'translator'}
  /** What keeps her world in step with what she writes, from AI Model. */
  | {readonly kind: 'world-keeper'}
  /** A bot's page: the home's own, or a character's. */
  | {
      readonly kind: 'bot';
      readonly target: ConfigTarget;
      readonly from: 'character' | 'telegram';
    }
  /** What the app knows of one plugin or connector, from Advanced. */
  | {
      readonly kind: 'plugin';
      readonly namespace: RuntimeConfigSectionNamespace;
      readonly id: string;
    }
  /**
   * A character file the person chose, and what the daemon said of it:
   * who she is and what adding her would do, or why she cannot be added
   * from it. Nothing of the file outlives the page.
   */
  | {
      readonly kind: 'add';
      /** The file's name on the person's computer. */
      readonly fileName: string;
      /** The file's bytes as they were read, sent again to add her; none when it holds no character. */
      readonly bytes?: Uint8Array<ArrayBuffer>;
      readonly preview: CharacterPreviewOutcome;
      /** Her picture as the file holds it, made once, as an `<img>` draws it; none when it holds none. */
      readonly picture?: string;
      /** What the daemon said when adding her did not land. */
      readonly problem?: string;
      /** The page the file was chosen from, which Cancel goes back to. */
      readonly from: SettingsPage;
    }
  /** Her page, asking whether to remove her, with what the daemon said when removing her did not land. */
  | {
      readonly kind: 'remove';
      readonly characterId: string;
      readonly problem?: string;
    }
  /**
   * An app on her phone, from her page; while `removing`, asking whether
   * to remove it, with what the daemon said when removing it did not land.
   */
  | {
      readonly kind: 'app';
      readonly characterId: string;
      readonly appId: string;
      readonly removing?: {readonly problem?: string};
    }
  /** Get More Apps: the App Store's apps for her, and adding one from a file, from her page. */
  | {readonly kind: 'get-apps'; readonly characterId: string}
  /**
   * An app's file the person chose for her, and what the daemon said of
   * it: what the app is and what adding it would replace, or why it adds
   * none. Nothing of the file outlives the page.
   */
  | {
      readonly kind: 'app-file';
      readonly characterId: string;
      /** The file's name on the person's computer. */
      readonly fileName: string;
      /** The file's text as it was read, sent again to add the app; none when it holds no app. */
      readonly text?: string;
      readonly preview: AppPreviewOutcome;
      /** What the daemon said when adding the app did not land. */
      readonly problem?: string;
    }
  /** What is known about her world, its lore, from her page. */
  | {readonly kind: 'lore'; readonly characterId: string}
  /** A passage of her world's lore, by its name, from Lore. */
  | {
      readonly kind: 'passage';
      readonly characterId: string;
      readonly passage: string;
    }
  /**
   * A plugin of her world, from her page; while `removing`, asking whether
   * to remove it, with what the daemon said when removing it did not land.
   */
  | {
      readonly kind: 'world-plugin';
      readonly characterId: string;
      readonly pluginId: string;
      readonly removing?: {readonly problem?: string};
    }
  /**
   * A plugin's file the person chose for her world, from her page, and what
   * the daemon said of it: what the plugin is and may do, or why it adds
   * none. Nothing of the file outlives the page.
   */
  | {
      readonly kind: 'plugin-file';
      readonly characterId: string;
      /** The file's name on the person's computer. */
      readonly fileName: string;
      /** The file's text as it was read, sent again to add the plugin; none when it holds no plugin. */
      readonly text?: string;
      readonly preview: PluginPreviewOutcome;
      /** What the daemon said when adding the plugin did not land. */
      readonly problem?: string;
    };

/** What stands in front of the chat: the settings window on a page, or the first run's welcome at a step. */
export type SettingsScreen =
  | {readonly kind: 'window'; readonly page: SettingsPage}
  | {readonly kind: 'welcome'; readonly step: 1 | 2 | 3};

/** One change on its way. */
export type Saving = {
  /** Its end is known by it: the end of an earlier change is not taken for this one's. */
  readonly ticket: number;
  readonly target: ConfigTarget;
  readonly place: SettingsPlace;
  /** The text it carried, none for a secret, which the tab keeps no copy of. */
  readonly text?: string;
  /** What the row held in the view the change was sent against. */
  readonly base: string;
  /** Whether it was sent again once already after someone else saved first. */
  readonly retried: boolean;
};

/** Where one value lives in a view: a host field, a section's switch, or a section's field. */
export type SettingsPlace =
  | {readonly kind: 'host'; readonly name: string}
  | {
      readonly kind: 'switch';
      readonly namespace: RuntimeConfigSectionNamespace;
      readonly id: string;
    }
  | {
      readonly kind: 'field';
      readonly namespace: RuntimeConfigSectionNamespace;
      readonly id: string;
      readonly name: string;
    };

/**
 * The settings in front of the chat, the window or the welcome, with the
 * views they draw from and what the person has typed; its rules live in
 * settings.ts.
 */
export type Settings = {
  readonly screen: SettingsScreen;
  /**
   * Each view as last read, by its target's key: the home's and each
   * character's. Every value the page shows is one of theirs.
   */
  readonly views: ReadonlyMap<string, ConfigView>;
  /** Row key → what is typed or clicked there and not saved; survives a re-read. */
  readonly edits: ReadonlyMap<string, string>;
  /** Row key → what the daemon said of the last change there. */
  readonly problems: ReadonlyMap<string, string>;
  readonly saving?: Saving;
  /** The row whose last change landed, and that change: its check shows for a moment. */
  readonly saved?: {readonly key: string; readonly ticket: number};
  /** Character id → her phone as last read, while a page about her apps was open. */
  readonly phones: ReadonlyMap<string, PhoneOutcome>;
  /** Character id → the App Store's apps for her as last read, by Get More Apps or an app's page. */
  readonly catalogs: ReadonlyMap<string, StoreOutcome>;
  /** Character id → her needs as last read, or as the person's change left them, by her page or her Needs page. */
  readonly needs: ReadonlyMap<string, NeedsOutcome>;
  /** Character id → her world as last read, by her page. */
  readonly worlds: ReadonlyMap<string, WorldOutcome>;
};

/**
 * The tab's value: what waits for the person's answer, whose rules are
 * dock.ts's, the windows of hers beside the chat, whose rules are
 * her-windows.ts's, each character's portrait, whose rules are
 * portraits.ts's, and everything else it shows.
 */
export type WebState = Asking &
  HerWindows &
  Portraits & {
    readonly connection: Connection;
    readonly health?: GatewayHealth;
    /** The one open DM. */
    readonly thread?: Thread;
    /** The settings window or the welcome, when one is open in front of the chat. */
    readonly settings?: Settings;
    /**
     * The window's Advanced switch: what most people never need is shown
     * while it is on. The window remembers it, not the home.
     */
    readonly advanced: boolean;
    /** Client message id → a pending line; kept across a switch of threads. */
    readonly pending: ReadonlyMap<string, PendingLine>;
    /**
     * Conversation id → what a person has typed there and not sent. Kept
     * per conversation, so looking at another character loses nothing and a
     * line that did not reach her goes back where it was written.
     */
    readonly composers: ReadonlyMap<string, string>;
    /**
     * Conversation id → the turn in progress there, for every conversation
     * and not only the one on screen, as the daemon last said it: whose turn
     * it is, and whether she is writing.
     */
    readonly turns: ReadonlyMap<string, RunningTurn>;
    /**
     * The conversations whose turn has her using her phone: a round of it
     * called a tool of her phone, and her next message has not come. The
     * page works it out from the stream alone, so a snapshot starts without.
     */
    readonly phoning: ReadonlySet<string>;
    /**
     * The characters with a reply this tab has not shown: one committed to
     * a conversation that was not the thread on screen, whatever began her
     * turn. Her name carries a dot, one however many wait, until her chat
     * opens. The tab's own, so a reload starts without.
     */
    readonly unseen: ReadonlySet<string>;
    /**
     * What the page has to say that belongs to no thread: how a turn did
     * not complete, a confirmation that expired, a verb the daemon refused.
     * A person who sees the whole roster is told about the whole roster, so
     * a notice about a character names it, and a failure after a failure
     * is a second notice — nothing the daemon said is overwritten by the
     * next thing it says. The same sentence twice is one notice, since the
     * answer and the stream both report a turn's end. The person's next act
     * spends them all.
     */
    readonly notices: readonly string[];
  };

/** How a line ended, from the daemon's answer to it or from the stream. */
export type LineEnding = {
  readonly status: TurnStatus;
  /** Whether the line is in the log; the daemon says, and only it knows. */
  readonly committed: boolean;
  readonly message?: string;
};

export type Opened = Extract<OpenOutcome, {status: 'opened'}>;

/** The plugin that puts her phone in her hands: a tool it provides is one of her phone's. */
export const phonePlugin = 'phone';

/** The stamp every tab puts on its lines; a tab tells its own apart by id, not by it. */
export const webSource = 'web';

export const initialState: WebState = {
  connection: {status: 'connecting'},
  advanced: false,
  confirmations: [],
  pairings: [],
  herSettings: new Map(),
  pending: new Map(),
  composers: new Map(),
  turns: new Map(),
  phoning: new Set(),
  ...noWindows,
  ...noPortraits,
  unseen: new Set(),
  notices: [],
};

/** A character as the person sees it named, wherever the page speaks of one. */
export function characterName(state: WebState, characterId: string): string {
  return (
    state.health?.characters.find(character => character.id === characterId)
      ?.displayName ?? characterId
  );
}

/** The character the page takes when it takes one: the first who is on, else the first. */
export function firstCharacter(state: WebState): CharacterSummary | undefined {
  const characters = state.health?.characters ?? [];

  return characters.find(character => character.enabled) ?? characters[0];
}

/** The character who is on when exactly one is: her chat opens by itself. */
export function onlyCharacterOn(state: WebState): CharacterSummary | undefined {
  const on =
    state.health?.characters.filter(character => character.enabled) ?? [];

  return on.length === 1 ? on[0] : undefined;
}

/** What the person has typed in the thread on screen. */
export function composerText(state: WebState): string {
  return state.thread === undefined
    ? ''
    : (state.composers.get(state.thread.conversationId) ?? '');
}

/** What she is doing that a thread shows where her next message will be. */
export type Doing = 'phoning' | 'typing';

/**
 * What she is doing in `conversationId` that its thread shows: using her
 * phone, in a turn of her own as in a line's; else typing, while she
 * writes in a turn a line began. Her writing in a turn of her own shows
 * nothing: nobody waits on it.
 */
export function doingIn(
  state: WebState,
  conversationId: string,
): Doing | undefined {
  if (state.phoning.has(conversationId)) {
    return 'phoning';
  }

  const turn = state.turns.get(conversationId);

  return turn?.clientMessageId !== undefined && turn.writing
    ? 'typing'
    : undefined;
}

/**
 * Every `ready` is the truth: the roster, the waiting confirmations and
 * pairing requests, and the turns in progress replace what the tab held —
 * how a turn ended is still news, and whether she is using her phone in
 * one is the stream's to say again — and what the thread shows is set
 * aside for the newest page the session reads next, kept on screen and
 * stitched to nothing that comes.
 */
export function installSnapshot(
  state: WebState,
  snapshot: GatewayReady,
): WebState {
  const waiting = new Set(snapshot.confirmations.map(pending => pending.id));
  let next: WebState = {
    ...rosterSaid(state, snapshot.health),
    connection: {status: 'live'},
    confirmations: snapshot.confirmations,
    pairings: snapshot.pairings,
    turns: new Map(snapshot.turns.map(turn => [turn.conversationId, turn])),
    phoning: new Set(),
    ...(state.thread === undefined ? {} : {thread: setAside(state.thread)}),
  };

  // A card the snapshot does not carry ended while the tab was away, and
  // the frame that said how is not replayed: the person hears that their
  // chance to answer passed, which is all this tab can know.
  for (const card of state.confirmations) {
    if (!waiting.has(card.id)) {
      next = noticed(
        next,
        `${characterName(state, card.characterId)}: A confirmation ended while this page was away.`,
      );
    }
  }

  return next;
}

/**
 * The thread set aside for the newest page read next: still on screen,
 * stitched to nothing that comes, and past every cursor it held.
 */
export function setAside(thread: Thread): Thread {
  return {
    ...thread,
    stale: [...(thread.stale ?? []), ...thread.messages],
    messages: [],
    earlier: undefined,
    unread: undefined,
  };
}

/**
 * The stream is down until the next `ready`, so the page says it is
 * connecting again: what it shows is from before, and a line sent now
 * waits for that `ready` to go.
 */
export function streamLost<State extends Connected>(state: State): State {
  return state.connection.status === 'live'
    ? {...state, connection: {status: 'connecting'}}
    : state;
}

/**
 * The stream is back where it left off: the daemon still held the last
 * frame this tab applied, so what follows is what it missed, and nothing
 * on screen moves. A refused address stays refused.
 */
export function streamResumed<State extends Connected>(state: State): State {
  return state.connection.status === 'connecting'
    ? {...state, connection: {status: 'live'}}
    : state;
}

/**
 * The address will never work again: the page stops taking new lines,
 * and every confirmation and pairing request waiting, the card that said
 * how one ended and every turn in progress go, since an answer would never
 * reach the daemon, nor a turn's end the page. A line already sent stays
 * as it is, with the id it was sent under — a token dies when a daemon
 * restarts, and a line it committed just before is one the log can still
 * be asked about. Turning it back into ordinary text would lose the only
 * name it can be recognised by.
 */
export function connectionRefused(state: WebState, message: string): WebState {
  return {
    ...dockCleared(state),
    connection: {status: 'refused', message},
    confirmations: [],
    pairings: [],
    turns: new Map(),
    phoning: new Set(),
  };
}

/** Said once: the same news twice — a frame seen again — is the same notice. */
export function noticed(state: WebState, notice: string): WebState {
  return state.notices.includes(notice)
    ? state
    : {...state, notices: [...state.notices, notice]};
}

/** The person's next act — a send, an open, an answer, a start — spends them. */
export function noticeSpent(state: WebState): WebState {
  return state.notices.length === 0 ? state : {...state, notices: []};
}

/**
 * A thread whose page could not be read says so on itself, not in the
 * page's notice: a turn that failed and a page that would not load are
 * different news, and neither may erase the other. Said only for the
 * conversation on screen — a read of another is no news about the thread
 * in front of the person. Which read is still worth applying is the
 * session's to judge, since it holds the ones in flight.
 */
export function pageUnread(
  state: WebState,
  conversationId: string,
  message: string,
): WebState {
  return withThread(state, thread =>
    thread.conversationId === conversationId
      ? threadUnread(thread, message)
      : thread,
  );
}

/** `thread` says why its last page could not be read. */
export function threadUnread(thread: Thread, message: string): Thread {
  return thread.unread === message ? thread : {...thread, unread: message};
}

/**
 * The thread opens for its newest page, with what its last turn left to
 * say, and what she wrote while it was not on screen is in front of the
 * person now. Opening the thread already on screen — a person clicking
 * the character they are reading — sets it aside rather than emptying
 * it, as a reconnect does, so a page that cannot be read leaves the
 * conversation in front of them.
 */
export function threadOpened(state: WebState, opened: Opened): WebState {
  const unseen = new Set(state.unseen);

  unseen.delete(opened.characterId);

  return {...state, thread: threadFor(state.thread, opened), unseen};
}

/**
 * The thread `opened` names, waiting for its newest page: `thread`, when
 * it is that one, set aside, or else a thread of its own.
 */
export function threadFor(thread: Thread | undefined, opened: Opened): Thread {
  const {conversationId, characterId} = opened;

  return thread?.conversationId === conversationId
    ? setAside(thread)
    : {characterId, conversationId, stale: [], messages: []};
}

export function composerChanged(state: WebState, text: string): WebState {
  return state.thread === undefined || composerText(state) === text
    ? state
    : composing(state, state.thread.conversationId, text);
}

/**
 * A page of the log, and the log's word on every line this tab is
 * waiting for: a page that carries a line proves the daemon took it, and
 * the line stops waiting. A page says nothing by lacking one — it holds
 * a hundred messages, and a busy turn can put more than that between a
 * line and now — so a page's silence never says a line did not reach her.
 *
 * A page for the thread on screen lands on it as `threadRead` reads one.
 */
export function historyPageRead(
  state: WebState,
  conversationId: string,
  request: HistoryPage,
  outcome: HistoryOutcome,
): WebState {
  return withThread(state, thread =>
    thread.conversationId === conversationId
      ? threadRead(thread, request, outcome)
      : thread,
  );
}

/**
 * A page of `thread`'s log, as `request` asked for it. The newest page is
 * the thread. What was shown before its first message — earlier pages —
 * stays before it, and what arrived live after its last message stays
 * after it; a page that meets nothing shown is the whole thread, and what
 * was shown came live after it. What a reconnect set aside is replaced. An
 * earlier page goes in front and moves the cursor on. A message the thread
 * already shows is shown once, from a page or from a frame, so reading the
 * same page twice changes nothing. A page that could not be read says so
 * on the thread.
 */
export function threadRead(
  thread: Thread,
  request: HistoryPage,
  outcome: HistoryOutcome,
): Thread {
  if (outcome.status !== 'ok') {
    return threadUnread(thread, outcome.message);
  }

  const messages = outcome.messages.map(messageOf);
  // A page answers whatever the thread last said about being read.
  const read: Thread = {...thread, unread: undefined};

  return request.before === undefined
    ? newestPage(read, messages, outcome.earlier)
    : earlierPage(read, messages, outcome.earlier);
}

/**
 * Every line of this tab's that a page carries: the daemon took it, and
 * the line stops waiting. The log's word on a line is not the same job
 * as showing a thread — a page read for a conversation nobody is looking
 * at still says whose lines it holds.
 */
export function linesTaken(state: WebState, outcome: HistoryOutcome): WebState {
  if (outcome.status !== 'ok') {
    return state;
  }

  let next = state;

  for (const {clientMessageId} of outcome.messages) {
    if (clientMessageId !== undefined && next.pending.has(clientMessageId)) {
      next = settled(next, clientMessageId);
    }
  }

  return next;
}

/** In front of the thread, once; the cursor moves on to what precedes it. */
function earlierPage(
  thread: Thread,
  messages: readonly Message[],
  earlier: string | undefined,
): Thread {
  const shown = new Set(thread.messages.map(message => message.messageId));

  return {
    ...thread,
    messages: [
      ...messages.filter(message => !shown.has(message.messageId)),
      ...thread.messages,
    ],
    earlier,
  };
}

/** The thread itself, with the earlier pages before it and what came live after. */
function newestPage(
  thread: Thread,
  messages: readonly Message[],
  earlier: string | undefined,
): Thread {
  const onPage = new Set(messages.map(message => message.messageId));
  const first = thread.messages.findIndex(message =>
    onPage.has(message.messageId),
  );

  // Nothing shown is on the page. What the thread shows came after this
  // page was asked for when the thread was set aside for it, and belongs
  // after it; otherwise it is history this tab read before falling more
  // than a page behind, which cannot be placed against the page at all —
  // so the page is the thread, and Load earlier asks for the rest.
  if (first === -1) {
    return {
      ...thread,
      stale: undefined,
      messages:
        thread.stale === undefined
          ? messages
          : [...messages, ...thread.messages],
      earlier,
    };
  }

  const last = thread.messages.findLastIndex(message =>
    onPage.has(message.messageId),
  );
  const before = thread.messages.slice(0, first);
  const after = thread.messages
    .slice(last + 1)
    .filter(message => !onPage.has(message.messageId));

  return {
    ...thread,
    stale: undefined,
    messages: [...before, ...messages, ...after],
    // Earlier pages already shown keep their cursor; the page's is for a thread that starts at it.
    earlier: before.length === 0 ? earlier : thread.earlier,
  };
}

/** The composer's line becomes pending under its id, for the open thread, sending. */
export function lineSent(state: WebState, clientMessageId: string): WebState {
  const {thread} = state;
  const text = composerText(state).trim();

  if (thread === undefined || text.length === 0) {
    return state;
  }

  const pending = new Map(state.pending);

  pending.set(clientMessageId, {
    conversationId: thread.conversationId,
    characterId: thread.characterId,
    text,
    state: 'sending',
  });

  return {
    ...noticeSpent(composing(state, thread.conversationId, '')),
    pending,
  };
}

/**
 * The daemon's answer to a send of a line. In her inbox, now or already,
 * a line on its way is delivered; one whose end came first stays as it
 * ended. A refusal or a failure is the line's end, as `lineEnded` takes
 * it: a duplicate is the one refusal whose line is in the log, as a turn
 * took it under this same id.
 */
export function lineAnswered(
  state: WebState,
  characterId: string,
  clientMessageId: string,
  outcome: SubmitOutcome,
): WebState {
  if (outcome.status === 'queued' || outcome.status === 'already_queued') {
    const line = state.pending.get(clientMessageId);

    return line?.state === 'sending'
      ? lineGot(state, clientMessageId, line, 'delivered')
      : state;
  }

  return lineEnded(state, characterId, clientMessageId, {
    status: outcome.status,
    committed:
      outcome.status === 'refused' && outcome.reason === 'duplicate_submission',
    message: outcome.message,
  });
}

/**
 * A line's end, however it reaches the tab — the daemon's refusal of a
 * send, or the stream's word on its turn — said at once, naming its
 * character, this tab's line or another surface's. The end says whether
 * the line is in the log: one that is not did not reach her, and stays in
 * the thread it was written in, open or not, until the person takes it
 * back; one that is is the thread's, settled here, and the page or the
 * frame shows it where it landed — which may be far back, for a line the
 * daemon took long before. The page works none of this out — an answer
 * can beat the frame that would show the line, a stream is ordered only
 * within one connection, and a page of the log is a hundred messages, not
 * the whole of it — the daemon says. `completed` says only that.
 */
export function lineEnded(
  state: WebState,
  characterId: string,
  clientMessageId: string,
  ending: LineEnding,
): WebState {
  const line = state.pending.get(clientMessageId);
  let next = state;

  if (line !== undefined) {
    next = ending.committed
      ? settled(state, clientMessageId)
      : lineGot(state, clientMessageId, line, 'not_delivered');
  }

  return ending.status === 'completed'
    ? next
    : noticed(
        next,
        `${characterName(state, characterId)}: ${
          ending.message ?? `The turn was ${ending.status}.`
        }`,
      );
}

/**
 * The person takes back a line that did not reach her: it leaves the
 * thread, and its words go into its own conversation's message box, after
 * what is there, to send again, change or drop.
 */
export function lineTakenBack(
  state: WebState,
  clientMessageId: string,
): WebState {
  const line = state.pending.get(clientMessageId);

  if (line === undefined) {
    return state;
  }

  const typed = state.composers.get(line.conversationId) ?? '';

  return composing(
    settled(state, clientMessageId),
    line.conversationId,
    typed.length === 0 ? line.text : `${typed} ${line.text}`,
  );
}

/**
 * The lines the page sends again by itself, each under its own id, on a
 * new stream, once she is ready, or when a send met no answer: every line
 * still on its way. One that did not reach her waits for the person.
 */
export function linesOnTheirWay(
  state: WebState,
): ReadonlyMap<string, PendingLine> {
  return new Map(
    [...state.pending].filter(([, line]) => line.state !== 'not_delivered'),
  );
}

/**
 * A line a tab kept, as the browser gave it back: data, read as such, and
 * none unless it is a line. One kept without a state, by an earlier build,
 * is on its way.
 */
export function keptLine(kept: unknown): PendingLine | undefined {
  if (typeof kept !== 'object' || kept === null) {
    return undefined;
  }

  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- each field is unknown until it is read as its own kind
  const {conversationId, characterId, text, state} = kept as Record<
    string,
    unknown
  >;

  return typeof conversationId === 'string' &&
    typeof characterId === 'string' &&
    typeof text === 'string'
    ? {
        conversationId,
        characterId,
        text,
        state:
          state === 'delivered' || state === 'not_delivered'
            ? state
            : 'sending',
      }
    : undefined;
}

/** A home is a world of its own: what was written for another one is not this one's. */
export function forgetWritten(state: WebState): WebState {
  return state.composers.size === 0 && state.pending.size === 0
    ? state
    : {...state, composers: new Map(), pending: new Map()};
}

/**
 * The daemon answered a click on a card with the news that the request
 * was not waiting any more: its deadline had passed, or another surface
 * settled it while this tab's stream was away. It is the same news the
 * cancelled frame carries, said the same way, so whichever reaches the
 * tab first the person hears it once.
 */
export function confirmationGone(
  state: WebState,
  id: string,
  outcome: AnswerOutcome['status'],
): WebState {
  const card = state.confirmations.find(pending => pending.id === id);

  if (card === undefined) {
    return state;
  }

  // The broker cancels what expires, so an expiry is the same news the
  // cancelled frame carries and is said the same way. A request the
  // daemon does not know is another matter: another surface may have
  // approved it, and its tool may have run, so the page says only that
  // it is not waiting — never that it was cancelled, which would invite
  // a person to do a settled thing again.
  return outcome === 'expired'
    ? cancelled(state, id, card.characterId, 'expired')
    : noticed(
        withoutConfirmation(state, id),
        `${characterName(state, card.characterId)}: A confirmation is no longer waiting.`,
      );
}

/**
 * A confirmation that ended without this tab's answer, and why the
 * person's click did nothing. One that ran out says so on its card while
 * it is in front.
 */
function cancelled(
  state: WebState,
  id: string,
  characterId: string,
  reason: ConfirmationCancelReason,
): WebState {
  const name = characterName(state, characterId);

  return reason === 'expired'
    ? noticed(
        withoutConfirmation(
          askEnded(state, confirmationKey(id), 'expired'),
          id,
        ),
        `${name}: A confirmation expired before it was answered.`,
      )
    : noticed(
        withoutConfirmation(state, id),
        `${name}: A confirmation was cancelled when the character stopped.`,
      );
}

function withoutConfirmation(state: WebState, id: string): WebState {
  return {
    ...state,
    confirmations: state.confirmations.filter(pending => pending.id !== id),
  };
}

/**
 * The daemon's answer to a click on a pairing card. A settlement is left
 * to the settled frame, which removes the card. An expiry is the news
 * that frame carries, said the same way, so whichever reaches the tab
 * first the person hears it once. A request the daemon does not know may
 * have been answered on another surface either way, so the page says only
 * that it is not waiting. An approval that could not be written leaves the
 * request waiting: the card stays, and the person hears why.
 */
export function pairingGone(
  state: WebState,
  code: string,
  outcome: PairingSettleOutcome,
): WebState {
  const card = state.pairings.find(pairing => pairing.code === code);

  if (card === undefined) {
    return state;
  }

  switch (outcome.status) {
    case 'settled':
      return state;
    case 'expired':
      return pairingExpired(state, card);
    case 'unknown':
      return noticed(
        withoutPairing(state, code),
        'A pairing request is no longer waiting.',
      );
    case 'failed':
      return noticed(state, outcome.message);
  }
}

/**
 * A pairing request whose hour ran out unanswered, said the same way
 * whichever news of it comes first, and on its card while it is in front.
 */
function pairingExpired(
  state: WebState,
  {code, subject}: Pick<PairingRequest, 'code' | 'subject'>,
): WebState {
  return noticed(
    withoutPairing(askEnded(state, pairingKey(code), 'expired'), code),
    `A pairing request expired before it was answered: ${subject.label}, code ${code}.`,
  );
}

function withoutPairing(state: WebState, code: string): WebState {
  return {
    ...state,
    pairings: state.pairings.filter(pairing => pairing.code !== code),
  };
}

export function applyEvent(state: WebState, event: GatewayEvent): WebState {
  switch (event.kind) {
    case 'state_changed':
      return withCharacter(state, event.characterId, character =>
        summaryOf(character, event.state, event.message),
      );
    case 'maintenance_failed':
      return withCharacter(state, event.characterId, character => ({
        ...character,
        maintenance: {at: event.at, message: event.message},
      }));
    case 'health_changed':
      // The daemon's word on the roster, in order with every state frame.
      return rosterSaid(state, event.health);
    case 'phone_changed':
      // What her phone holds is her phone's window's to read.
      return state;
    case 'world_changed':
      // Nothing of her world shows in the chat.
      return state;
    case 'confirmation_requested':
      return state.confirmations.some(pending => pending.id === event.id)
        ? state
        : {
            ...askArrived(state),
            confirmations: [...state.confirmations, pendingOf(event)],
          };
    case 'confirmation_settled':
      // The card was on the page whoever raised it, so its end is too,
      // with the daemon's reason when nobody answered.
      return event.decision === 'cancelled'
        ? cancelled(state, event.id, event.characterId, event.reason)
        : withoutConfirmation(
            askEnded(
              state,
              confirmationKey(event.id),
              answerOf(event.decision),
            ),
            event.id,
          );
    case 'pairing_requested':
      return state.pairings.some(pairing => pairing.code === event.code)
        ? state
        : {
            ...askArrived(state),
            pairings: [...state.pairings, pairingOf(event)],
          };
    case 'pairing_settled':
      return event.decision === 'expired'
        ? pairingExpired(state, event)
        : withoutPairing(
            askEnded(state, pairingKey(event.code), answerOf(event.decision)),
            event.code,
          );
    case 'turn_progress':
      return progressed(state, event);
    case 'turn_running': {
      // The daemon's word on the turn replaces the tab's copy whole, and
      // her writing again is her going on.
      const running = {
        ...state,
        turns: new Map(state.turns).set(event.conversationId, runningOf(event)),
      };

      return running;
    }
    case 'turn_completed': {
      const ended = sheWentOn(
        withoutTurnEnded(state, event),
        event.characterId,
      );

      // A turn of her own, which no line began, ends unsaid: nobody asked
      // for anything.
      return event.clientMessageId === undefined
        ? ended
        : lineEnded(ended, event.characterId, event.clientMessageId, {
            status: event.status,
            committed: event.committed,
            ...(event.message === undefined
              ? event.reason === undefined
                ? {}
                : {message: event.reason}
              : {message: event.message}),
          });
    }
  }
}

/** The person's answer as the card that asked says it, from whichever surface it came. */
function answerOf(decision: Answer): Answered {
  return decision === 'approved' ? 'allowed' : 'not_allowed';
}

/**
 * A step of a turn, in whichever conversation it ran: a line the daemon
 * took settles, whichever thread it went to; whether she is using her
 * phone moves with the turn's tool calls and replies, and a reply of hers
 * is her going on; a committed message joins the thread on screen; and a
 * reply of hers committed anywhere else is one the person has not seen.
 */
function progressed(
  state: WebState,
  event: Extract<GatewayEvent, {kind: 'turn_progress'}>,
): WebState {
  const {progress} = event;
  const taken =
    progress.kind === 'user_message' &&
    state.pending.has(progress.clientMessageId)
      ? settled(state, progress.clientMessageId)
      : state;
  const used =
    progress.kind === 'visible_reply'
      ? sheWentOn(phoneUse(taken, event), event.characterId)
      : phoneUse(taken, event);

  if (state.thread?.conversationId === event.conversationId) {
    return withThread(used, thread => committed(thread, progress));
  }

  return progress.kind === 'visible_reply'
    ? replyUnseen(used, event.characterId)
    : used;
}

/**
 * She is using her phone from a call of one of its tools in a turn of hers
 * the tab holds, whatever began the turn, until her next message comes.
 * Her phone's tools are known by the plugin that provides them, as the
 * daemon names it.
 */
function phoneUse(
  state: WebState,
  {conversationId, progress}: Extract<GatewayEvent, {kind: 'turn_progress'}>,
): WebState {
  if (progress.kind === 'visible_reply') {
    return withoutPhoning(state, conversationId);
  }

  return progress.kind === 'tool_call_completed' &&
    progress.pluginId === phonePlugin &&
    state.turns.has(conversationId) &&
    !state.phoning.has(conversationId)
    ? {...state, phoning: new Set(state.phoning).add(conversationId)}
    : state;
}

/** Her next message came, or her turn ended: she is not using her phone in it any more. */
function withoutPhoning(state: WebState, conversationId: string): WebState {
  if (!state.phoning.has(conversationId)) {
    return state;
  }

  const phoning = new Set(state.phoning);

  phoning.delete(conversationId);

  return {...state, phoning};
}

/** A reply of hers landed where the person was not looking: one dot beside her name, however many land. */
function replyUnseen(state: WebState, characterId: string): WebState {
  return state.unseen.has(characterId)
    ? state
    : {...state, unseen: new Set(state.unseen).add(characterId)};
}

/** A committed message of the thread joins it; the log holds the rest. */
export function committed(
  thread: Thread,
  progress: Extract<GatewayEvent, {kind: 'turn_progress'}>['progress'],
): Thread {
  return progress.kind === 'user_message' || progress.kind === 'visible_reply'
    ? {
        ...thread,
        messages: appendMessage(
          thread.messages,
          messageOf({
            ...progress,
            role: progress.kind === 'user_message' ? 'user' : 'character',
          }),
        ),
      }
    : thread;
}

function withThread(
  state: WebState,
  update: (thread: Thread) => Thread,
): WebState {
  if (state.thread === undefined) {
    return state;
  }

  const thread = update(state.thread);

  return thread === state.thread ? state : {...state, thread};
}

/** The turn the frame says, with the stamps of the line that began it when one did. */
function runningOf(
  event: Extract<GatewayEvent, {kind: 'turn_running'}>,
): RunningTurn {
  return {
    characterId: event.characterId,
    conversationId: event.conversationId,
    ...(event.source === undefined ? {} : {source: event.source}),
    ...(event.clientMessageId === undefined
      ? {}
      : {clientMessageId: event.clientMessageId}),
    writing: event.writing,
  };
}

/**
 * A turn ends at its own completion, never at another's: the end of
 * another line's turn, or of a turn of her own, which names no line,
 * leaves it running. Her using her phone in it ends with it.
 */
function withoutTurnEnded(
  state: WebState,
  ended: Extract<GatewayEvent, {kind: 'turn_completed'}>,
): WebState {
  const turn = state.turns.get(ended.conversationId);

  if (
    turn === undefined ||
    turn.source !== ended.source ||
    turn.clientMessageId !== ended.clientMessageId
  ) {
    return state;
  }

  const turns = new Map(state.turns);

  turns.delete(ended.conversationId);

  return withoutPhoning({...state, turns}, ended.conversationId);
}

/** The line is in the log, whichever thread it went to, or the person took it back: it is pending no more. */
function settled(state: WebState, clientMessageId: string): WebState {
  const pending = new Map(state.pending);

  pending.delete(clientMessageId);

  return {...state, pending};
}

/** `line`, which is `clientMessageId`'s, got as far as `got`. */
function lineGot(
  state: WebState,
  clientMessageId: string,
  line: PendingLine,
  got: LineState,
): WebState {
  return line.state === got
    ? state
    : {
        ...state,
        pending: new Map(state.pending).set(clientMessageId, {
          ...line,
          state: got,
        }),
      };
}

/** One conversation's unsent text; empty means nothing is being written there. */
function composing(
  state: WebState,
  conversationId: string,
  text: string,
): WebState {
  const composers = new Map(state.composers);

  if (text.length === 0) {
    composers.delete(conversationId);
  } else {
    composers.set(conversationId, text);
  }

  return {...state, composers};
}

/**
 * The roster as the daemon says it now. The settings window leaves the
 * page of a character it no longer lists; one it has not listed yet is on
 * her way, and her page stays.
 */
function rosterSaid(state: WebState, health: GatewayHealth): WebState {
  const listed = new Set(health.characters.map(character => character.id));
  let next: WebState = {...state, health};

  for (const character of state.health?.characters ?? []) {
    if (!listed.has(character.id)) {
      next = characterLeft(next, character.id);
    }
  }

  return next;
}

/**
 * A character is gone: the settings window leaves a page of hers for
 * You, and so does the page a preview goes back to.
 */
export function characterLeft(state: WebState, characterId: string): WebState {
  const {settings} = state;

  if (settings?.screen.kind !== 'window') {
    return state;
  }

  const page = pageWithout(settings.screen.page, characterId);

  return page === settings.screen.page
    ? state
    : {...state, settings: {...settings, screen: {kind: 'window', page}}};
}

function pageWithout(page: SettingsPage, characterId: string): SettingsPage {
  if (page.kind === 'add') {
    const from = pageWithout(page.from, characterId);

    return from === page.from ? page : {...page, from};
  }

  return characterOfPage(page) === characterId ? {kind: 'you'} : page;
}

/** The character a page of the window is about, when it is about one. */
function characterOfPage(page: SettingsPage): string | undefined {
  switch (page.kind) {
    case 'character':
    case 'remove':
    case 'feature':
    case 'character-model':
    case 'translation-notes':
    case 'needs':
    case 'app':
    case 'get-apps':
    case 'app-file':
    case 'lore':
    case 'passage':
    case 'world-plugin':
    case 'plugin-file':
      return page.characterId;
    case 'bot':
      return page.target.scope === 'character'
        ? page.target.characterId
        : undefined;
    case 'account':
      return page.from?.characterId;
    default:
      return undefined;
  }
}

function withCharacter(
  state: WebState,
  characterId: string,
  update: (character: CharacterSummary) => CharacterSummary,
): WebState {
  if (state.health === undefined) {
    return state;
  }

  return {
    ...state,
    health: {
      ...state.health,
      characters: state.health.characters.map(character =>
        character.id === characterId ? update(character) : character,
      ),
    },
  };
}

/**
 * A state change names the problem when it is one; a state without a
 * message has none. A fresh start clears the last boot's maintenance
 * note, as the runtime does.
 */
function summaryOf(
  character: CharacterSummary,
  state: CharacterSummary['state'],
  diagnostic: string | undefined,
): CharacterSummary {
  return {
    id: character.id,
    displayName: character.displayName,
    ...(character.portrait === undefined ? {} : {portrait: character.portrait}),
    ...(character.language === undefined ? {} : {language: character.language}),
    enabled: character.enabled,
    builtIn: character.builtIn,
    state,
    ...(diagnostic === undefined ? {} : {diagnostic}),
    ...(character.maintenance === undefined || state === 'starting'
      ? {}
      : {maintenance: character.maintenance}),
  };
}

function pendingOf(
  event: Extract<GatewayEvent, {kind: 'confirmation_requested'}>,
): PendingConfirmation {
  return {
    characterId: event.characterId,
    id: event.id,
    request: event.request,
    deadlineAt: event.deadlineAt,
    ...(event.turn === undefined ? {} : {turn: event.turn}),
  };
}

function pairingOf(
  event: Extract<GatewayEvent, {kind: 'pairing_requested'}>,
): PairingRequest {
  return {
    connectorId: event.connectorId,
    code: event.code,
    subject: event.subject,
    source: event.source,
    requestedAt: event.requestedAt,
    expiresAt: event.expiresAt,
  };
}

/** A committed message from a frame or a page, each of its forms as the wire means it. */
function messageOf(source: {
  readonly messageId: string;
  readonly role: VisibleMessageRole;
  readonly speakerName: string;
  readonly text: string;
  readonly written?: string;
  readonly translation?: string;
  readonly sentAt: string;
  readonly readAt?: string;
  readonly app: string;
  readonly clientMessageId?: string;
}): Message {
  return {
    messageId: source.messageId,
    role: source.role,
    speakerName: source.speakerName,
    text: source.text,
    ...(source.written === undefined ? {} : {written: source.written}),
    ...(source.translation === undefined
      ? {}
      : {translation: source.translation}),
    sentAt: source.sentAt,
    ...(source.readAt === undefined ? {} : {readAt: source.readAt}),
    app: source.app,
    ...(source.clientMessageId === undefined
      ? {}
      : {clientMessageId: source.clientMessageId}),
  };
}

/** A message the page already shows — from a page, or the same frame twice — is shown once. */
function appendMessage(
  messages: readonly Message[],
  message: Message,
): readonly Message[] {
  return messages.some(shown => shown.messageId === message.messageId)
    ? messages
    : [...messages, message];
}
