import {served} from './server.ts';
import {attachEvidence} from './wait.ts';

export type CatalogServer = {
  readonly env: {readonly PROJECT02_TEST_APP_CATALOG: string};
  readonly requests: readonly string[];
  readonly publish: (path: string, text: string) => void;
  readonly away: () => void;
};

export async function startCatalogServer(): Promise<CatalogServer> {
  const requests: string[] = [];
  const published = new Map<string, string>();
  let reachable = true;
  const {port} = await served((request, response) => {
    const path = (request.url ?? '').replace(/^\//u, '');
    const text = published.get(path);

    requests.push(path);

    if (!reachable) {
      request.socket.destroy();
    } else if (text === undefined) {
      response.writeHead(404).end();
    } else {
      response
        .writeHead(200, {'content-type': 'text/plain; charset=utf-8'})
        .end(text);
    }
  });

  attachEvidence(() => `catalog server: ${requests.join(', ')}`);

  return {
    env: {PROJECT02_TEST_APP_CATALOG: `http://127.0.0.1:${String(port)}`},
    requests,
    publish: (path, text) => {
      published.set(path, text);
    },
    away: () => {
      reachable = false;
    },
  };
}
