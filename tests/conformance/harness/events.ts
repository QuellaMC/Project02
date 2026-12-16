import {checkFrame} from './schema.ts';
import type {Address} from './daemon.ts';
import {onTestFinished} from './runner.ts';
import {attachEvidence, failure, within} from './wait.ts';

/** One server-sent event as it came: data lines joined by LF, a comment line's text. */
export type Frame = {
  readonly id?: string;
  readonly event?: string;
  readonly data?: string;
  readonly comment?: string;
};

export type Events = {
  /** Every frame so far, in order. */
  readonly frames: readonly Frame[];
  /** The first frame after the one `next` last returned that matches, as soon as it is here. */
  readonly next: (match: (frame: Frame) => boolean) => Promise<Frame>;
  /** What `find` finds in every frame so far, as soon as they hold `what`; unlike `next`, it moves nothing. */
  readonly holding: <T>(
    what: string,
    find: (frames: readonly Frame[]) => T | undefined,
  ) => Promise<T>;
  /** Settles when the daemon ends the stream, and fails if it breaks off instead. */
  readonly ended: () => Promise<void>;
};

/** `GET /api/events`, from the ready frame that opens it. */
export async function openEvents(daemon: Address): Promise<Events> {
  const abort = new AbortController();

  onTestFinished(() => {
    abort.abort();
  });

  const response = await within(
    'the event stream to open',
    fetch(new URL('/api/events', daemon.origin), {
      headers: {authorization: `Bearer ${daemon.token}`},
      signal: abort.signal,
    }),
  );

  if (response.status !== 200 || response.body === null) {
    throw failure(
      `The event stream answered ${String(response.status)}: ${await within(
        "the event stream's refusal to be read",
        response.text(),
      )}`,
    );
  }

  const frames: Frame[] = [];
  let arrival = Promise.withResolvers<undefined>();
  let over = false;
  /** A frame the contract does not describe, which fails the test whether or not it looks again. */
  let mismatch: Error | undefined;
  const wake = (): void => {
    arrival.resolve(undefined);
    arrival = Promise.withResolvers();
  };
  const parser = createFrameParser(frame => {
    frames.push(frame);
    wake();
  });
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  const reading = (async () => {
    for (;;) {
      const {done, value} = await reader.read();

      if (done) {
        parser.end();

        return;
      }

      try {
        parser.feed(value);
      } catch (error: unknown) {
        if (error instanceof Error) {
          mismatch = error;
        }

        throw error;
      }
    }
  })();

  onTestFinished(() => {
    if (mismatch !== undefined) {
      throw mismatch;
    }
  });

  let taken = 0;
  const end = (): void => {
    over = true;
    wake();
  };

  // Awaited by `ended`; a stream nobody asks about may break off unheard.
  reading.then(end, end);
  attachEvidence(
    () =>
      `events from ${daemon.origin}:\n${frames.map(describeFrame).join('\n')}`,
  );

  /** What `find` finds in the frames once they hold it, unless the stream breaks or ends first. */
  const held = async <T>(
    what: string,
    find: (frames: readonly Frame[]) => T | undefined,
  ): Promise<T> => {
    for (;;) {
      const found = find(frames);

      if (found !== undefined) {
        return found;
      }

      if (mismatch !== undefined) {
        throw mismatch;
      }

      if (over) {
        throw failure(`The stream ended before ${what}.`);
      }

      await arrival.promise;
    }
  };

  return {
    frames,
    next: match =>
      within(
        'the next matching frame',
        held('the next matching frame', () => {
          const index = frames.findIndex(
            (frame, at) => at >= taken && match(frame),
          );
          const frame = frames[index];

          if (frame !== undefined) {
            taken = index + 1;
          }

          return frame;
        }),
      ),
    holding: (what, find) => within(what, held(what, find)),
    ended: () => within('the stream to end', reading),
  };
}

/** A frame of this kind whose JSON data holds everything the pattern names. */
export function frameOf(
  event: string,
  pattern: object = {},
): (frame: Frame) => boolean {
  return frame => frame.event === event && holds(dataOf(frame), pattern);
}

/** A frame of a turn of the character's own: one that carries no line's stamps. */
export function own(
  event: 'turn_running' | 'turn_completed',
  characterId = 'mira',
): (frame: Frame) => boolean {
  return frame => {
    if (!frameOf(event, {characterId})(frame)) {
      return false;
    }

    const data = dataOf(frame);

    return !('source' in data) && !('clientMessageId' in data);
  };
}

export function dataOf(frame: Frame | undefined): Record<string, unknown> {
  return JSON.parse(frame?.data ?? '{}') as Record<string, unknown>;
}

export function confirmationId(frame: Frame): string {
  return (dataOf(frame) as {readonly id: string}).id;
}

/** The next turn of Mira's own as the stream tells it, from the frame that says it running to its completion, pings left out. */
export async function nextMoment(events: Events): Promise<readonly Frame[]> {
  const begun = await events.next(own('turn_running'));
  const ended = await events.next(own('turn_completed'));

  return events.frames
    .slice(events.frames.indexOf(begun), events.frames.indexOf(ended) + 1)
    .filter(frame => frame.comment === undefined);
}

/** Settles once the stream has been silent long enough to ping `count` times from now on. */
export async function silent(events: Events, count: number): Promise<void> {
  const from = events.frames.length;

  await events.holding(`${String(count)} pings`, frames =>
    frames.slice(from).filter(frame => frame.comment === 'ping').length >= count
      ? true
      : undefined,
  );
}

/** Objects by the keys the pattern names, arrays element by element, the rest by identity. */
function holds(value: unknown, pattern: unknown): boolean {
  if (typeof pattern !== 'object' || pattern === null) {
    return Object.is(value, pattern);
  }

  if (
    typeof value !== 'object' ||
    value === null ||
    Array.isArray(value) !== Array.isArray(pattern) ||
    (Array.isArray(value) &&
      Array.isArray(pattern) &&
      value.length !== pattern.length)
  ) {
    return false;
  }

  return Object.entries(pattern).every(([key, expected]) =>
    holds(Reflect.get(value, key), expected),
  );
}

/**
 * Lines end in LF, CRLF or CR, and a blank one ends a frame. A CR held back
 * as the possible first half of a CRLF is a line's end once the stream
 * ends; a line the stream ends in the middle of is not a line. A frame that
 * carries data is held to the contract before it is handed on.
 */
function createFrameParser(emit: (frame: Frame) => void): {
  readonly feed: (text: string) => void;
  readonly end: () => void;
} {
  const lineEnd = /\r\n|\r|\n/gu;
  // The line not yet ended, in the pieces it came in: joined once, when it
  // ends, so a line of megabytes costs its length once, however many
  // pieces it comes in.
  let pieces: string[] = [];
  // A CR at the very end of a piece may be the first half of a CRLF.
  let heldCr = false;
  let fields: {id?: string; event?: string; data?: string; comment?: string} =
    {};
  const take = (line: string): void => {
    if (line === '') {
      if (fields.data !== undefined) {
        checkFrame(fields.event, fields.data);
      }

      if (Object.keys(fields).length > 0) {
        emit(fields);
      }

      fields = {};

      return;
    }

    const colon = line.indexOf(':');
    const name = colon === -1 ? line : line.slice(0, colon);
    const value = colon === -1 ? '' : line.slice(colon + 1).replace(/^ /u, '');

    if (name === '') {
      fields.comment = value;
    } else if (name === 'data') {
      fields.data =
        fields.data === undefined ? value : `${fields.data}\n${value}`;
    } else if (name === 'id' || name === 'event') {
      fields[name] = value;
    }
  };
  const feed = (text: string): void => {
    const piece = heldCr ? `\r${text}` : text;
    let from = 0;

    heldCr = false;

    for (;;) {
      lineEnd.lastIndex = from;

      const end = lineEnd.exec(piece);

      if (end === null) {
        pieces.push(piece.slice(from));

        return;
      }

      pieces.push(piece.slice(from, end.index));

      if (end[0] === '\r' && end.index === piece.length - 1) {
        heldCr = true;

        return;
      }

      const line = pieces.join('');

      pieces = [];
      from = end.index + end[0].length;
      take(line);
    }
  };

  return {
    feed,
    end: () => {
      if (heldCr) {
        feed('\n');
      }
    },
  };
}

/**
 * The most of a frame's field a failure shows: a frame of a long message
 * holds megabytes, and a report of them takes a runner hours to print.
 */
const shownChars = 2000;

function describeFrame(frame: Frame): string {
  return Object.entries(frame)
    .map(
      ([field, value]) =>
        `${field}: ${
          value.length > shownChars
            ? `${value.slice(0, shownChars)}… (${String(value.length)} characters)`
            : value
        }`,
    )
    .join(' | ');
}
