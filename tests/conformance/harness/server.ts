import {
  createServer,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from 'node:http';
import type {AddressInfo} from 'node:net';

import {onTestFinished} from './runner.ts';
import {within} from './wait.ts';

export async function served(
  respond: (
    request: IncomingMessage,
    response: ServerResponse,
  ) => void | Promise<void>,
): Promise<{readonly server: Server; readonly port: number}> {
  const server = createServer((request, response) => {
    // A request that broke off has nobody left to answer.
    Promise.resolve(respond(request, response)).catch(() => {
      request.socket.destroy();
    });
  });

  await within(
    'the stub server to listen',
    new Promise<void>((resolve, reject) => {
      server.once('error', reject);
      server.listen(0, '127.0.0.1', () => {
        server.off('error', reject);
        resolve();
      });
    }),
  );
  onTestFinished(
    () =>
      new Promise<void>(resolve => {
        server.closeAllConnections();
        server.close(() => {
          resolve();
        });
      }),
  );

  return {server, port: (server.address() as AddressInfo).port};
}
