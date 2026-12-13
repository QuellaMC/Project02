import {afterEach, describe, expect, it, vi} from 'vitest';

import {createGatewayClient} from './client.ts';

/** A request as the platform's fetch was handed it. */
type Sent = {
  readonly url: string;
  readonly method: string | undefined;
  /** Its content type; null for one with no body. */
  readonly type: string | null;
  readonly body: unknown;
};

describe('gateway client paths', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /** Every request the client makes, answered with an empty JSON object. */
  function recordRequests(): readonly Sent[] {
    const requested: Sent[] = [];

    vi.stubGlobal(
      'fetch',
      vi.fn((input: string, init?: RequestInit) => {
        requested.push({
          url: input,
          method: init?.method,
          type: new Headers(init?.headers).get('content-type'),
          body: init?.body,
        });

        return Promise.resolve(
          new Response('{}', {
            status: 200,
            headers: {'content-type': 'application/json'},
          }),
        );
      }),
    );

    return requested;
  }

  function client() {
    return createGatewayClient({
      baseUrl: 'http://127.0.0.1:7777',
      token: 'token-1',
    });
  }

  it('sends a path parameter as one segment, whatever it holds', async () => {
    const requested = recordRequests();

    await client().history('conv a/b?c#d', {limit: 2});
    await client().removeCharacter('nova/../mira');
    await client().phoneScreen('mira', 'clock/..', 'alarms?all');

    expect(requested.map(({url, method}) => ({url, method}))).toEqual([
      {
        url: 'http://127.0.0.1:7777/api/conversations/conv%20a%2Fb%3Fc%23d/messages?limit=2',
        method: 'GET',
      },
      {
        url: 'http://127.0.0.1:7777/api/characters/nova%2F..%2Fmira',
        method: 'DELETE',
      },
      {
        url: 'http://127.0.0.1:7777/api/characters/mira/phone/apps/clock%2F../views/alarms%3Fall',
        method: 'GET',
      },
    ]);
  });

  it("sends a character file, an app file and a world plugin's file each as the file holds it, under its own type", async () => {
    const requested = recordRequests();
    const character = new Uint8Array([0x50, 0x4b, 0x03, 0x04, 0x14, 0x00]);
    const script = 'export const manifest = {};\n';
    const sent = (path: string, type: string, body: string | Uint8Array) => ({
      url: `http://127.0.0.1:7777${path}`,
      method: 'POST',
      type,
      body,
    });

    await client().previewCharacter(character);
    await client().addCharacter(character);
    await client().previewApp('mira', script);
    await client().addApp('mira', script);
    await client().previewPlugin('mira', script);
    await client().addPlugin('mira', script);

    expect(requested).toEqual([
      sent('/api/character-preview', 'application/octet-stream', character),
      sent('/api/characters', 'application/octet-stream', character),
      sent('/api/characters/mira/phone/app-preview', 'text/javascript', script),
      sent('/api/characters/mira/phone/apps', 'text/javascript', script),
      sent(
        '/api/characters/mira/world/plugin-preview',
        'text/javascript',
        script,
      ),
      sent('/api/characters/mira/world/plugins', 'text/javascript', script),
    ]);
  });
});
