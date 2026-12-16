import type {
  IncomingHttpHeaders,
  IncomingMessage,
  ServerResponse,
} from 'node:http';
import {text} from 'node:stream/consumers';

import {served} from './server.ts';
import {attachEvidence, within} from './wait.ts';

export type Mem0Request = {
  readonly method: string;
  readonly path: string;
  readonly headers: IncomingHttpHeaders;
  readonly text: string;
  readonly body: unknown;
};

export type Mem0Answer = {
  readonly status: number;
  readonly body?: unknown;
};

export type Mem0Held = {
  readonly arrived: () => Promise<Mem0Request>;
  readonly release: (answer: Mem0Answer) => void;
};

export type Mem0Server = {
  readonly baseUrl: string;
  readonly requests: readonly Mem0Request[];
  readonly answer: (path: string, ...answers: Mem0Answer[]) => void;
  readonly hold: (path: string) => Mem0Held;
};

type Scripted =
  | Mem0Answer
  | {
      readonly reached: (request: Mem0Request) => void;
      readonly released: Promise<Mem0Answer>;
    };

export async function startMem0Server(): Promise<Mem0Server> {
  const requests: Mem0Request[] = [];
  const scripts = new Map<string, Scripted[]>();
  const scriptOf = (path: string): Scripted[] => {
    const script = scripts.get(path) ?? [];

    scripts.set(path, script);

    return script;
  };
  const respond = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const body = await text(request);
    const recorded = {
      method: request.method ?? '',
      path: request.url ?? '',
      headers: request.headers,
      text: body,
      body: body === '' ? undefined : (JSON.parse(body) as unknown),
    };

    requests.push(recorded);

    const next = scriptOf(recorded.path).shift() ?? {
      status: 200,
      body: {results: []},
    };

    if ('released' in next) {
      next.reached(recorded);
      give(await next.released, response);
    } else {
      give(next, response);
    }
  };
  const {port} = await served(respond);

  attachEvidence(
    () =>
      `mem0 server: ${requests
        .map(request => `${request.method} ${request.path}`)
        .join(', ')}`,
  );

  return {
    baseUrl: `http://127.0.0.1:${String(port)}`,
    requests,
    answer: (path, ...answers) => {
      scriptOf(path).push(...answers);
    },
    hold: path => {
      const arrival = Promise.withResolvers<Mem0Request>();
      const release = Promise.withResolvers<Mem0Answer>();

      scriptOf(path).push({
        reached: arrival.resolve,
        released: release.promise,
      });

      return {
        arrived: () =>
          within(
            `the held request on ${path} to reach the mem0 server`,
            arrival.promise,
          ),
        release: release.resolve,
      };
    },
  };
}

function give(answer: Mem0Answer, response: ServerResponse): void {
  response
    .writeHead(answer.status, {'content-type': 'application/json'})
    .end(JSON.stringify(answer.body ?? {}));
}
