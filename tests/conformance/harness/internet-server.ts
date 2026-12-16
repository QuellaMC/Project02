import type {
  IncomingHttpHeaders,
  IncomingMessage,
  ServerResponse,
} from 'node:http';
import {text} from 'node:stream/consumers';

import {served} from './server.ts';
import {attachEvidence} from './wait.ts';

export type InternetRequest = {
  readonly method: string;
  /** An app's `https://<host>/<path>?<query>` arrives as `/<host>/<path>?<query>`. */
  readonly path: string;
  readonly headers: IncomingHttpHeaders;
  readonly body: string;
};

export type InternetAnswer = {
  readonly status: number;
  readonly headers?: Readonly<Record<string, string>>;
  readonly body?: string;
};

type Scripted = InternetAnswer | ((request: InternetRequest) => InternetAnswer);

export type InternetServer = {
  readonly env: {readonly PROJECT02_TEST_APP_INTERNET: string};
  readonly requests: readonly InternetRequest[];
  readonly answer: (path: string, ...answers: readonly Scripted[]) => void;
};

export async function startInternetServer(): Promise<InternetServer> {
  const requests: InternetRequest[] = [];
  const scripts = new Map<string, Scripted[]>();
  const respond = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const arrived = {
      method: request.method ?? '',
      path: request.url ?? '',
      headers: request.headers,
      body: await text(request),
    };

    requests.push(arrived);

    const next = scripts.get(arrived.path)?.shift() ?? {status: 404};
    const {status, headers, body} =
      typeof next === 'function' ? next(arrived) : next;

    response.writeHead(status, headers).end(body);
  };
  const {port} = await served(respond);

  attachEvidence(
    () =>
      `internet server: ${requests
        .map(request => `${request.method} ${request.path}`)
        .join(', ')}`,
  );

  return {
    env: {PROJECT02_TEST_APP_INTERNET: `http://127.0.0.1:${String(port)}`},
    requests,
    answer: (path, ...answers) => {
      scripts.set(path, [...(scripts.get(path) ?? []), ...answers]);
    },
  };
}
