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
  readonly headers: IncomingHttpHeaders;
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

export type ResponseEvent = {
  readonly type: string;
  readonly [field: string]: unknown;
};

export type Answer =
  | {readonly chunks: readonly unknown[]; readonly end?: 'cut'}
  | {readonly events: readonly ResponseEvent[]; readonly end?: 'cut'}
  | {readonly status: number; readonly body?: unknown};

export type Held = {
  readonly arrived: () => Promise<ModelRequest>;
  readonly release: (answer: Answer) => void;
};

export type Driven = {
  readonly arrived: () => Promise<ModelRequest>;
  readonly write: (chunks: readonly unknown[]) => void;
  readonly end: () => void;
};

export type ModelServer = {
  readonly settings: {
    readonly roleModelProvider: 'nvidia';
    readonly nvidiaApiKey: string;
    readonly nvidiaBaseUrl: string;
  };
  readonly openai: {
    readonly env: {readonly PROJECT02_TEST_OPENAI_API: string};
    readonly settings: {
      readonly roleModelProvider: 'openai';
      readonly openaiApiKey: string;
    };
  };
  readonly chatgpt: {
    readonly env: {readonly PROJECT02_TEST_CHATGPT_API: string};
    readonly settings: {readonly roleModelProvider: 'chatgpt'};
  };
  readonly anthropic: {
    readonly env: {readonly PROJECT02_TEST_ANTHROPIC_API: string};
    readonly settings: {
      readonly roleModelProvider: 'anthropic';
      readonly anthropicApiKey: string;
    };
  };
  readonly requests: readonly ModelRequest[];
  readonly answer: (...answers: Answer[]) => void;
  readonly hold: () => Held;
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

export function headed(text: string, app = 'Messages'): RegExp {
  const written = text.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&');

  return new RegExp(
    `^In ${app}, on [A-Z][a-z]+day, [A-Z][a-z]+ \\d{1,2}, \\d{4}, at \\d\\d:\\d\\d:\\n${written}$`,
    'u',
  );
}

export function systemLines(
  request: ModelRequest | undefined,
): readonly string[] {
  return messagesOf(request)
    .filter(message => message.role === 'system')
    .flatMap(message => String(message.content).split('\n'));
}

export function whatSheRead(
  request: ModelRequest | undefined,
): readonly string[] {
  return inFence(request, 'something_you_read');
}

export function whatCameBack(
  request: ModelRequest | undefined,
): readonly string[] {
  return inFence(request, 'memories');
}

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

export function herself(request: ModelRequest | undefined): string | undefined {
  const lines = systemLines(request);

  return lines[lines.findIndex(line => line.startsWith('- You are in ')) - 1];
}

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

function responseStream(events: readonly ResponseEvent[]): string {
  return events
    .map(event => `event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`)
    .join('');
}

function eventStream(chunks: readonly unknown[]): string {
  return chunks
    .map(
      chunk =>
        `data: ${typeof chunk === 'string' ? chunk : JSON.stringify(chunk)}\n\n`,
    )
    .join('');
}

export function content(words: string, ...cuts: number[]): unknown[] {
  return pieces(words, cuts).map(piece => ({
    choices: [{index: 0, delta: {content: piece}, finish_reason: null}],
  }));
}

/** The endpoint sends a call's id and name only with its first piece. */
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

export function reply(words: string): Answer {
  return {chunks: [...content(words), finish('stop')]};
}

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

export function pieces(whole: string, cuts: readonly number[]): string[] {
  return [0, ...cuts].map((start, at) => whole.slice(start, cuts[at]));
}

/** One turn gives the model its first round and 99 more. */
export function undecided(rounds = 100): Answer[] {
  return Array.from({length: rounds}, () => nothing);
}
