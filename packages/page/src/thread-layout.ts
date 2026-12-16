/**
 * The one conversation as a messaging app draws it: a time stands where
 * time has passed, with the app's name above it where the app changes; the
 * holder's own bubbles are in their app's colour; one sender's messages in
 * a row sit close together; and a line under the holder's newest message
 * says how far it got. The chat draws it in Messages as the person holds
 * it, theirs at the end of the line, a line of theirs not yet committed as
 * theirs sent now in Messages, and a translated message in both its forms;
 * her phone draws what went through one app as she holds it, the mirror of
 * the chat. Nothing here touches the DOM or reads a clock: the viewer's
 * clock comes in, so the rules are tested in Node.
 */
import type {
  ChatMessage,
  PhoneApp,
  VisibleMessageRole,
} from '@project02/wire/contract';
import type {LineState, PendingLine} from './store.ts';

/** The viewer's clock: the moment now, and the language and zone their system writes a time in. */
export type Clock = {
  readonly now: number;
  readonly locale: string;
  readonly timeZone: string;
};

/** A line of the person's not yet committed, under the id it was sent with. */
export type Pending = readonly [string, PendingLine];

/**
 * What the thread shows, in order: its messages; then what she is doing,
 * typing or using her phone, which is no message, while `between` says it
 * stands there; then the person's lines not yet committed.
 */
export type Shown = {
  readonly messages: readonly ChatMessage[];
  readonly between: boolean;
  readonly pending: readonly Pending[];
};

/** What stands above a message where time has passed or the app changed. */
export type Divider = {
  /** The app's name, where the app changes. */
  readonly app?: string;
  /** The day, as `Today` or `Mon, Nov 16`. */
  readonly day: string;
  /** The time, as the viewer's system writes one. */
  readonly time: string;
  /** When the message was sent, as the daemon writes a moment. */
  readonly at: string;
};

/** What stands under the holder's newest message: how far it got, and for one read, when. */
export type Status = {
  /** `Sending…`, `Delivered`, `Not Delivered` or `Read`. */
  readonly word: string;
  /**
   * When it was read: the time alone on the day it was read, and the day
   * on another, as a divider writes them; and that moment as the daemon
   * writes one.
   */
  readonly read?: {readonly when: string; readonly at: string};
};

/**
 * Whose screen a thread is drawn on, and in which app: the app it is
 * drawn in, which the first message follows, so that an app's name stands
 * only where the conversation moved away from it; whose messages are the
 * holder's own; and whether it says when the other read the holder's.
 */
export type Holder = {
  readonly app: string;
  readonly own: VisibleMessageRole;
  readonly reads: boolean;
};

/** Where a message stands and how its bubble looks. */
export type Placement = {
  /** What stands above it, where anything does. */
  readonly divider?: Divider;
  /** Whether it sits close under the message directly above it, the same sender's. */
  readonly joined: boolean;
  /** When it was sent, as a divider writes it: what its bubble says on hover. */
  readonly when: string;
  /** Whether it is the holder's own, at the end of the line. */
  readonly own: boolean;
  /** The holder's own bubble's colour, its app's; the other's keep their own. */
  readonly colour?: string;
  /** What stands under it, the holder's newest message, where anything does. */
  readonly status?: Status;
};

/** A message, or a line not yet committed, as its thread is drawn. */
export type Laid<T> = Placement & {readonly message: T};

/** Words a bubble draws, marked with her language when they are in it. */
export type Form = {readonly text: string; readonly lang?: string};

/** What a bubble draws: its words, and under them, when it has them, the same words in the other's language. */
export type Drawn = Form & {readonly translation?: Form};

/** What the rules read of a message: who sent it, when, and in which app. */
type Sent = Pick<ChatMessage, 'role' | 'sentAt' | 'app'>;

type App = {readonly name: string; readonly colour: string};

/** A day where the viewer is: its year, and the day counted from 1970. */
type CalendarDay = {readonly year: number; readonly day: number};

/** A moment as the viewer's clock writes it: the day it falls on, counted from 1970; that day in the page's words; and its time. */
export type Written = {
  readonly day: number;
  readonly words: string;
  readonly time: string;
};

/** The app's own chat, which every line of the page's is sent in. */
export const messagesApp = 'messages';

/** The page's own blue: the holder's own bubbles in Messages, and in any app the page does not know. */
const pageBlue = 'var(--link)';

/** Each app the page knows, by its id: its name, and the colour of the holder's own bubbles in it. */
const apps: ReadonlyMap<string, App> = new Map([
  [messagesApp, {name: 'Messages', colour: pageBlue}],
  ['telegram', {name: 'Telegram', colour: 'var(--telegram)'}],
]);

/** Longer than this after the message before it, a message has its time above it. */
const pause = 15 * 60_000;

const dayLength = 24 * 60 * 60_000;

/** What the line under a line not yet committed says, by how far it got; a message not yet read got as far as delivered. */
const lineWords: Readonly<Record<LineState, string>> = {
  sending: 'Sending…',
  delivered: 'Delivered',
  not_delivered: 'Not Delivered',
};

/** The person's chat: Messages, which shows what went through every app, theirs at the end of the line. */
export const chat: Holder = {app: messagesApp, own: 'user', reads: true};

/** Her phone, in the app `app`, which shows what went through it alone: hers at the end of the line, and the person's read of hers where the app shows reads. */
export function onHerPhone(app: Pick<PhoneApp, 'id' | 'showsReads'>): Holder {
  return {app: app.id, own: 'character', reads: app.showsReads};
}

/** What the head of her phone's thread in `app` says under the person's name: the app's name, but in Messages, the phone's own, nothing. */
export function labelOf(app: string): string | undefined {
  return app === messagesApp ? undefined : appOf(app).name;
}

/**
 * What the chat draws of a message: first the words its writer wrote, and
 * under them, when it has them, the same words in the other's language —
 * the person's line as they wrote it over what she read, her message over
 * its translation. What is in `language`, the language she speaks when
 * she has one of her own, is marked with it: her words, and the person's
 * line as she read it.
 */
export function drawnOf(message: ChatMessage, language?: string): Drawn {
  if (message.role === 'user') {
    return message.written === undefined
      ? {text: message.text}
      : {text: message.written, translation: formIn(message.text, language)};
  }

  return {
    ...formIn(message.text, language),
    ...(message.translation === undefined
      ? {}
      : {translation: {text: message.translation}}),
  };
}

/** `text` in `language`, the language she speaks when she has one of her own, marked with it. */
export function formIn(text: string, language?: string): Form {
  return language === undefined ? {text} : {text, lang: language};
}

/**
 * How the page writes the hour and minute of a moment, wherever it writes
 * one: as the viewer's system writes it, where they are, `6:50 PM` or
 * `18:50`, unless `place` names another language and zone.
 */
export function hourAndMinute(
  place?: Pick<Clock, 'locale' | 'timeZone'>,
): Intl.DateTimeFormat {
  return new Intl.DateTimeFormat(place?.locale, {
    timeZone: place?.timeZone,
    hour: 'numeric',
    minute: '2-digit',
  });
}

/**
 * The thread as `holder` draws it, the person's chat unless another is
 * named: each message, then each line not yet committed, with where it
 * stands and how its bubble looks. A line that did not reach her says so
 * under it, whichever it is. Under the holder's newest message besides —
 * the last line still on its way, when there is one — stands how far it
 * got: for a line on its way, as far as the daemon has said; for a
 * message, `Read` and when once it was read where the holder's app says
 * so, and `Delivered` until then or where it does not.
 */
export function laidOut(
  shown: Shown,
  clock: Clock,
  holder: Holder = chat,
): {
  readonly messages: readonly Laid<ChatMessage>[];
  readonly pending: readonly Laid<Pending>[];
} {
  const write = writer(clock);
  const lay = layer(write, holder);
  const messages = shown.messages.map(message => lay.next(message, message));

  if (shown.between) {
    lay.apart();
  }

  const sentNow: Sent = {
    role: 'user',
    sentAt: new Date(clock.now).toISOString(),
    app: messagesApp,
  };
  const stateOf = (placed: Laid<Pending>): LineState => placed.message[1].state;
  const said = (placed: Laid<Pending>): Laid<Pending> => ({
    ...placed,
    status: {word: lineWords[stateOf(placed)]},
  });
  const pending = shown.pending
    .map(line => lay.next(line, sentNow))
    .map(placed =>
      stateOf(placed) === 'not_delivered' ? said(placed) : placed,
    );
  const onItsWay = pending.findLastIndex(
    placed => stateOf(placed) !== 'not_delivered',
  );
  const sent = pending[onItsWay];

  if (sent !== undefined) {
    return {messages, pending: pending.with(onItsWay, said(sent))};
  }

  const newest = messages.findLastIndex(placed => placed.own);
  const last = messages[newest];

  if (last === undefined) {
    return {messages, pending};
  }

  return {
    messages: messages.with(newest, {
      ...last,
      status: reached(
        write,
        clock.now,
        holder.reads ? last.message.readAt : undefined,
      ),
    }),
    pending,
  };
}

/**
 * What stands under a message, the holder's newest, read at `readAt`:
 * `Read` and when, the time alone on the day it was read and the day on
 * another, as a divider writes them, with that moment as the daemon
 * writes one; while it was not read, `Delivered`.
 */
function reached(
  write: (at: number) => Written,
  now: number,
  readAt: string | undefined,
): Status {
  if (readAt === undefined) {
    return {word: lineWords.delivered};
  }

  return {
    word: 'Read',
    read: {when: whenOf(write, now, Date.parse(readAt)), at: readAt},
  };
}

/**
 * A moment where no day stands above it, as `write` writes it at `now`:
 * the time alone on the day it falls on, and the day on another.
 */
export function whenOf(
  write: (at: number) => Written,
  now: number,
  at: number,
): string {
  const {day, words, time} = write(at);

  return day === write(now).day ? time : words;
}

export function momentsOf(clock: Clock): (at: string) => string {
  const write = writer(clock);

  return at => whenOf(write, clock.now, Date.parse(at));
}

/** An app by its id; one the page does not know goes by its id, in the page's blue. */
function appOf(id: string): App {
  return apps.get(id) ?? {name: id, colour: pageBlue};
}

/**
 * Lays messages out one after another, as `holder` draws the thread, each
 * moment written by `write`. A divider stands before a message that is the
 * first, or was sent on another day, more than 15 minutes after, or in
 * another app than the message before it, whoever wrote that; the first
 * counts as following the app the thread is drawn in, so an app's name
 * stands only where the conversation moved to it. A message sits close
 * under the one directly above it when the same sender wrote both and no
 * divider stands between.
 */
function layer(
  write: (at: number) => Written,
  holder: Holder,
): {
  readonly next: <T>(message: T, sent: Sent) => Laid<T>;
  /** Something that is no message stands here: the next message is under it. */
  readonly apart: () => void;
} {
  let before:
    | {readonly at: number; readonly day: number; readonly app: string}
    | undefined;
  let above: VisibleMessageRole | undefined;

  return {
    next: (message, sent) => {
      const at = Date.parse(sent.sentAt);
      const {day, words, time} = write(at);
      const named = sent.app !== (before?.app ?? holder.app);
      const divided =
        before === undefined ||
        named ||
        day !== before.day ||
        at - before.at > pause;
      const joined = !divided && above === sent.role;
      const app = appOf(sent.app);
      const own = sent.role === holder.own;

      before = {at, day, app: sent.app};
      above = sent.role;

      return {
        message,
        ...(divided
          ? {
              divider: {
                ...(named ? {app: app.name} : {}),
                day: words,
                time,
                at: sent.sentAt,
              },
            }
          : {}),
        joined,
        when: `${words} ${time}`,
        own,
        ...(own ? {colour: app.colour} : {}),
      };
    },
    apart: () => {
      above = undefined;
    },
  };
}

/**
 * How the viewer's clock writes a moment: the day it falls on where they
 * are, counted from 1970; that day in the page's words — `Today`,
 * `Yesterday`, the weekday within the five days before that, so that a
 * weekday never names today's a week ago, the date in this year, and the
 * date with its year in another — and the time, hour and minute, as their
 * system writes one. Her world's window words its days and times by it too.
 */
export function writer({
  now,
  locale,
  timeZone,
}: Clock): (at: number) => Written {
  const calendar = new Intl.DateTimeFormat('en-US', {
    timeZone,
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
  });
  const weekday = new Intl.DateTimeFormat('en-US', {timeZone, weekday: 'long'});
  const thisYear = new Intl.DateTimeFormat('en-US', {
    timeZone,
    weekday: 'short',
    month: 'short',
    day: 'numeric',
  });
  const anotherYear = new Intl.DateTimeFormat('en-US', {
    timeZone,
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  });
  const time = hourAndMinute({locale, timeZone});
  const dayOf = (at: number): CalendarDay => {
    const parts = calendar.formatToParts(at);
    const part = (type: Intl.DateTimeFormatPartTypes) =>
      Number(parts.find(found => found.type === type)?.value);
    const year = part('year');

    return {
      year,
      day: Date.UTC(year, part('month') - 1, part('day')) / dayLength,
    };
  };
  const today = dayOf(now);
  const wordsOf = (at: number, {year, day}: CalendarDay): string => {
    const daysAgo = today.day - day;

    if (daysAgo === 0) {
      return 'Today';
    }

    if (daysAgo === 1) {
      return 'Yesterday';
    }

    if (daysAgo >= 2 && daysAgo <= 6) {
      return weekday.format(at);
    }

    return (year === today.year ? thisYear : anotherYear).format(at);
  };

  return at => {
    const date = dayOf(at);

    return {day: date.day, words: wordsOf(at, date), time: time.format(at)};
  };
}
