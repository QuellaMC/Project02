/**
 * A model on loopback for every service, in its protocol: OpenAI's chat
 * completions as NVIDIA's settings reach it, a server of the person's own;
 * OpenAI's Responses as the switches of the OpenAI API and of a ChatGPT
 * plan's service name it in their places; and Anthropic's Messages as the
 * Claude API's switch names it in its place. It answers each request with
 * the next answer the test scripted, and it keeps every request the daemon
 * sent.
 */
import type {
  IncomingHttpHeaders,
  IncomingMessage,
  ServerResponse,
} from 'node:http';
import {text} from 'node:stream/consumers';

import {served} from './server.ts';
import {attachEvidence, within} from './wait.ts';
import type {Wire} from './wire.ts';

export type ModelRequest = {
  readonly path: string;
  readonly authorization: string | undefined;
  /** Every header it carried, by its name in lower case. */
  readonly headers: IncomingHttpHeaders;
  /** The body as it came. */
  readonly text: string;
  readonly body: unknown;
};

type Tool = {readonly function: {readonly name: string}};

export type ChatMessage = {
  readonly role: string;
  readonly content: string | null;
  readonly tool_calls?: readonly {
    readonly id: string;
    readonly function: {readonly name: string; readonly arguments: string};
  }[];
  readonly tool_call_id?: string;
};

/** One event of a response the Responses or the Messages protocol streams: its type, and whatever its type carries. */
export type ResponseEvent = {
  readonly type: string;
  readonly [field: string]: unknown;
};

/** How the server answers one request. */
export type Answer =
  /** Streamed: each chunk a `data:` line, then `[DONE]`, unless the stream is cut. */
  | {readonly chunks: readonly unknown[]; readonly end?: 'cut'}
  /** Streamed as the Responses and the Messages protocols stream, ending after its last event unless the stream is cut. */
  | {readonly events: readonly ResponseEvent[]; readonly end?: 'cut'}
  | {readonly status: number; readonly body?: unknown};

export type Held = {
  /** The request, once it reached the server. */
  readonly arrived: () => Promise<ModelRequest>;
  readonly release: (answer: Answer) => void;
};

/**
 * A streamed answer the test writes piece by piece, at its own pace. The
 * headers go out with the first piece, and an empty piece sends them
 * alone.
 */
export type Driven = {
  readonly arrived: () => Promise<ModelRequest>;
  readonly write: (chunks: readonly unknown[]) => void;
  /** Ends the answer as its protocol does: chat completions with `[DONE]`, a response or a message with its last event. */
  readonly end: () => void;
};

export type ModelServer = {
  /** The `project02` settings of a home's `config.json` that point the daemon here as NVIDIA's. */
  readonly settings: {
    readonly roleModelProvider: 'nvidia';
    readonly nvidiaApiKey: string;
    readonly nvidiaBaseUrl: string;
  };
  /**
   * The OpenAI API here, under `/openai/v1`: the switch that names this
   * server in its place, for the daemon's environment, and the `project02`
   * settings that choose it with a key.
   */
  readonly openai: {
    readonly env: {readonly PROJECT02_TEST_OPENAI_API: string};
    readonly settings: {
      readonly roleModelProvider: 'openai';
      readonly openaiApiKey: string;
    };
  };
  /**
   * A ChatGPT plan's service here, under `/chatgpt`: the switch that names
   * this server in its place, for the daemon's environment, and the
   * `project02` settings that choose it, which the home's sign-in connects.
   */
  readonly chatgpt: {
    readonly env: {readonly PROJECT02_TEST_CHATGPT_API: string};
    readonly settings: {readonly roleModelProvider: 'chatgpt'};
  };
  /**
   * The Claude API here, under `/anthropic/v1`: the switch that names this
   * server in its place, for the daemon's environment, and the `project02`
   * settings that choose it with a key.
   */
  readonly anthropic: {
    readonly env: {readonly PROJECT02_TEST_ANTHROPIC_API: string};
    readonly settings: {
      readonly roleModelProvider: 'anthropic';
      readonly anthropicApiKey: string;
    };
  };
  readonly requests: readonly ModelRequest[];
  /** The answers to the next requests, in order. */
  readonly answer: (...answers: Answer[]) => void;
  /** The next request waits for the test to release it; never released, it is silence. */
  readonly hold: () => Held;
  /** The next request is answered as the test writes, piece by piece. */
  readonly stream: () => Driven;
};

type Scripted =
  | Answer
  | {
      readonly reached: (request: ModelRequest) => void;
      readonly released: Promise<Answer>;
    }
  | {
      readonly reached: (request: ModelRequest) => void;
      readonly drive: (response: ServerResponse, request: ModelRequest) => void;
    };

export async function startModelServer(): Promise<ModelServer> {
  const requests: ModelRequest[] = [];
  const script: Scripted[] = [];
  const respond = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const body = await text(request);
    const recorded = {
      path: request.url ?? '',
      authorization: request.headers.authorization,
      headers: request.headers,
      text: body,
      body: body === '' ? undefined : (JSON.parse(body) as unknown),
    };

    requests.push(recorded);

    if (
      !recorded.path.endsWith('/chat/completions') &&
      !recorded.path.endsWith('/responses') &&
      !recorded.path.endsWith('/messages')
    ) {
      response.writeHead(404).end();

      return;
    }

    const next = script.shift() ?? {
      status: 400,
      body: {
        error: {
          message: `The model server has no answer for request ${String(requests.length)}.`,
        },
      },
    };

    if ('drive' in next) {
      next.reached(recorded);
      next.drive(response, recorded);
    } else if ('released' in next) {
      next.reached(recorded);
      give(await next.released, request, response);
    } else {
      give(next, request, response);
    }
  };
  const {port} = await served(respond);

  attachEvidence(
    () =>
      `model server: ${String(requests.length)} request(s), ${String(script.length)} scripted answer(s) left`,
  );

  return {
    settings: {
      roleModelProvider: 'nvidia',
      nvidiaApiKey: 'model-server-key',
      nvidiaBaseUrl: `http://127.0.0.1:${String(port)}/v1`,
    },
    openai: {
      env: {
        PROJECT02_TEST_OPENAI_API: `http://127.0.0.1:${String(port)}/openai/v1`,
      },
      settings: {
        roleModelProvider: 'openai',
        openaiApiKey: 'openai-server-key',
      },
    },
    chatgpt: {
      env: {
        PROJECT02_TEST_CHATGPT_API: `http://127.0.0.1:${String(port)}/chatgpt`,
      },
      settings: {roleModelProvider: 'chatgpt'},
    },
    anthropic: {
      env: {
        PROJECT02_TEST_ANTHROPIC_API: `http://127.0.0.1:${String(port)}/anthropic/v1`,
      },
      settings: {
        roleModelProvider: 'anthropic',
        anthropicApiKey: 'anthropic-server-key',
      },
    },
    requests,
    answer: (...answers) => {
      script.push(...answers);
    },
    hold: () => {
      const arrival = Promise.withResolvers<ModelRequest>();
      const release = Promise.withResolvers<Answer>();

      script.push({reached: arrival.resolve, released: release.promise});

      return {
        arrived: () =>
          within('the held request to reach the model server', arrival.promise),
        release: release.resolve,
      };
    },
    stream: () => {
      const arrival = Promise.withResolvers<ModelRequest>();
      let response: ServerResponse | undefined;
      let last = '';
      let pending: string[] = [];
      let ended = false;
      const flush = (): void => {
        if (response === undefined) {
          return;
        }

        for (const piece of pending) {
          response.write(piece);
        }

        pending = [];

        if (ended) {
          response.end(last);
        }
      };

      script.push({
        reached: arrival.resolve,
        drive: (driven, request) => {
          response = driven.writeHead(200, {
            'content-type': 'text/event-stream',
          });
          last = request.path.endsWith('/chat/completions')
            ? 'data: [DONE]\n\n'
            : '';
          flush();
        },
      });

      return {
        arrived: () =>
          within(
            'the driven request to reach the model server',
            arrival.promise,
          ),
        write: chunks => {
          pending.push(eventStream(chunks));
          flush();
        },
        end: () => {
          ended = true;
          flush();
        },
      };
    },
  };
}

/** The messages a request showed the model, in order. */
export function messagesOf(
  request: ModelRequest | undefined,
): readonly ChatMessage[] {
  return (
    (request?.body as {readonly messages?: readonly ChatMessage[]} | undefined)
      ?.messages ?? []
  );
}

export function conversationIn(
  request: ModelRequest | undefined,
): readonly ChatMessage[] {
  const messages = messagesOf(request);

  return messages.slice(
    messages.findIndex(message => message.role !== 'system'),
  );
}

export function toolsOf(request: ModelRequest | undefined): readonly Tool[] {
  return (
    (request?.body as {readonly tools?: readonly Tool[]} | undefined)?.tools ??
    []
  );
}

export function toolNames(
  request: ModelRequest | undefined,
): readonly string[] {
  return toolsOf(request).map(tool => tool.function.name);
}

/**
 * A line of the person's as the model reads it: under the heading of the
 * app it came in and when it was sent, then its text as written. The time
 * is matched by its shape, never by the clock.
 */
export function headed(text: string, app = 'Messages'): RegExp {
  const written = text.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&');

  return new RegExp(
    `^In ${app}, on [A-Z][a-z]+day, [A-Z][a-z]+ \\d{1,2}, \\d{4}, at \\d\\d:\\d\\d:\\n${written}$`,
    'u',
  );
}

/** The lines of the system messages a request showed the model. */
export function systemLines(
  request: ModelRequest | undefined,
): readonly string[] {
  return messagesOf(request)
    .filter(message => message.role === 'system')
    .flatMap(message => String(message.content).split('\n'));
}

/** What a request gave her as something she read, in the message her turn opens with: each heading and the lines under it, none when it gave her nothing. */
export function whatSheRead(
  request: ModelRequest | undefined,
): readonly string[] {
  return inFence(request, 'something_you_read');
}

/** What came back to her in a request as her own memories, in the message her turn opens with: each a bullet and the lines under it, none when nothing came back. */
export function whatCameBack(
  request: ModelRequest | undefined,
): readonly string[] {
  return inFence(request, 'memories');
}

/** The lines inside the fence `tag` of the message a request's turn opens with, none when it has no such fence. */
function inFence(
  request: ModelRequest | undefined,
  tag: string,
): readonly string[] {
  const lines = String(
    messagesOf(request).findLast(message => message.role === 'user')?.content,
  ).split('\n');
  const opened = lines.indexOf(`<${tag}>`);

  // Past the fence's tag and the line that says what is inside it.
  return opened < 0 ? [] : lines.slice(opened + 2, lines.indexOf(`</${tag}>`));
}

export function whereShe(
  request: ModelRequest | undefined,
): string | undefined {
  return systemLines(request).find(line => line.startsWith('- You are in '));
}

/** The note just before the one on where she is in her world, which is the note of herself when her world has anything to say of her. */
export function herself(request: ModelRequest | undefined): string | undefined {
  const lines = systemLines(request);

  return lines[lines.findIndex(line => line.startsWith('- You are in ')) - 1];
}

/** What a request told the model each tool call it made answered, in order. */
export function toolResults(request: ModelRequest | undefined): unknown[] {
  return messagesOf(request)
    .filter(message => message.role === 'tool')
    .map(message => JSON.parse(message.content ?? 'null') as unknown);
}

function give(
  answer: Answer,
  request: IncomingMessage,
  response: ServerResponse,
): void {
  if ('status' in answer) {
    response
      .writeHead(answer.status, {'content-type': 'application/json'})
      .end(
        JSON.stringify(
          answer.body ?? {error: {message: `HTTP ${String(answer.status)}`}},
        ),
      );
  } else {
    const [streamed, last] =
      'events' in answer
        ? [responseStream(answer.events), '']
        : [eventStream(answer.chunks), 'data: [DONE]\n\n'];

    response.writeHead(200, {'content-type': 'text/event-stream'});
    // Out now, so a stream that is then cut had opened.
    response.flushHeaders();
    response.write(streamed, () => {
      // Cut once the response has handed the chunks to the socket, which it
      // may do a tick later, and ended, not destroyed: they still go out first.
      if (answer.end === 'cut') {
        request.socket.end();
      }
    });

    if (answer.end === undefined) {
      response.end(last);
    }
  }
}

/** Each event as the Responses and the Messages protocols stream it: an `event:` line naming it, and a `data:` line of its JSON. */
function responseStream(events: readonly ResponseEvent[]): string {
  return events
    .map(event => `event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`)
    .join('');
}

/** Each chunk a `data:` line: an object as its JSON, a string as written. */
function eventStream(chunks: readonly unknown[]): string {
  return chunks
    .map(
      chunk =>
        `data: ${typeof chunk === 'string' ? chunk : JSON.stringify(chunk)}\n\n`,
    )
    .join('');
}

/** Plain content, one chunk per piece, cut at the given offsets. */
export function content(words: string, ...cuts: number[]): unknown[] {
  return pieces(words, cuts).map(piece => ({
    choices: [{index: 0, delta: {content: piece}, finish_reason: null}],
  }));
}

/** A tool call as the endpoint streams one: its id and name come with the first piece of its arguments. */
export function toolCall(
  call: {
    readonly index: number;
    readonly id: string;
    readonly name: string;
    readonly arguments: string;
  },
  ...cuts: number[]
): unknown[] {
  return pieces(call.arguments, cuts).map((piece, at) => ({
    choices: [
      {
        index: 0,
        delta: {
          tool_calls: [
            {
              index: call.index,
              ...(at === 0 ? {id: call.id, type: 'function'} : {}),
              function: {
                ...(at === 0 ? {name: call.name} : {}),
                arguments: piece,
              },
            },
          ],
        },
        finish_reason: null,
      },
    ],
  }));
}

/** The character speaking through `send_message`, its arguments cut at the given offsets. */
export function visibleReply(words: string, ...cuts: number[]): unknown[] {
  return toolCall(
    {
      index: 0,
      id: 'call_reply',
      name: 'send_message',
      arguments: JSON.stringify({text: words}),
    },
    ...cuts,
  );
}

export function finish(reason: string): unknown {
  return {choices: [{index: 0, delta: {}, finish_reason: reason}]};
}

export function usage(tokens: {
  readonly prompt_tokens: number;
  readonly completion_tokens: number;
}): unknown {
  return {
    choices: [],
    usage: {
      ...tokens,
      total_tokens: tokens.prompt_tokens + tokens.completion_tokens,
    },
  };
}

/** The words as a whole reply: plain content, finished. */
export function reply(words: string): Answer {
  return {chunks: [...content(words), finish('stop')]};
}

/** The model calling these tools, each with its input, and nothing else in that round. */
export function calling(
  ...calls: readonly (readonly [name: string, input: object])[]
): Answer {
  return {
    chunks: [
      ...calls.flatMap(([name, input], index) =>
        toolCall({
          index,
          id: `call_${String(index)}`,
          name,
          arguments: JSON.stringify(input),
        }),
      ),
      finish('tool_calls'),
    ],
  };
}

export const nothing: Answer = {chunks: [finish('stop')]};

export const refused: Answer = {
  status: 400,
  body: {error: {message: 'No translations today.'}},
};

export function rejected(toolName: string, reason: string, message: string) {
  return {status: 'rejected', pluginId: 'phone', toolName, reason, message};
}

export async function asksForTone(wire: Wire, tone: string): Promise<Answer> {
  const view = (await wire.configView({
    scope: 'character',
    characterId: 'mira',
  })) as {readonly fingerprint: string};

  return calling([
    'runtime_plugin_config_update',
    {
      pluginId: 'reply-style',
      fieldName: 'tone',
      operation: 'set',
      value: tone,
      expectedFingerprint: view.fingerprint,
    },
  ]);
}

/** `whole` cut at the given offsets. */
export function pieces(whole: string, cuts: readonly number[]): string[] {
  return [0, ...cuts].map((start, at) => whole.slice(start, cuts[at]));
}

/**
 * A model that never decides, for as many rounds as one turn gives it:
 * each answer neither replies nor calls a tool, so it is refused, and the
 * turn ends rejected once its rounds — the first and 99 more — are spent.
 */
export function undecided(rounds = 100): Answer[] {
  return Array.from({length: rounds}, () => nothing);
}
