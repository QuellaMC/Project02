import {describe, expect, it, vi} from 'vitest';

import type {GatewayClient} from '@project02/wire/client';
import type {SubmitOutcome} from '@project02/wire/contract';
import {createSession} from './session.ts';
import type {Follower} from './surface.ts';

/** The daemon as a session meets it: its client, whose posts all wait for `post`, and the stream the session follows. */
const daemon = vi.hoisted(() => {
  const post = Promise.withResolvers<SubmitOutcome>();
  const client: Pick<
    GatewayClient,
    'openDirectConversation' | 'history' | 'deliver' | 'phone' | 'world'
  > = {
    openDirectConversation: vi.fn<GatewayClient['openDirectConversation']>(
      characterId =>
        Promise.resolve({
          status: 'opened',
          conversationId: 'conv-nova',
          characterId,
        }),
    ),
    history: vi.fn<GatewayClient['history']>(conversationId =>
      Promise.resolve({
        status: 'ok',
        conversationId,
        characterId: 'nova',
        messages: [],
      }),
    ),
    deliver: vi.fn<GatewayClient['deliver']>(() => post.promise),
    phone: () => Promise.reject(new Error('She has no phone here.')),
    world: () => Promise.reject(new Error('She has no world here.')),
  };

  return {post, client, followed: Promise.withResolvers<Follower>()};
});

vi.mock(import('./surface.ts'), async importOriginal => ({
  ...(await importOriginal()),
  clientFor: () => daemon.client as GatewayClient,
  follow: (_client, follower) => {
    daemon.followed.resolve(follower);
  },
}));

describe('web session', () => {
  it('posts a line once while its post is on its way, though she becomes ready meanwhile and every line on its way is accounted for', async () => {
    vi.stubGlobal('window', new EventTarget());
    vi.stubGlobal('document', {hasFocus: () => true});

    const session = createSession('http://127.0.0.1/');
    const stream = await daemon.followed.promise;

    await session.open('nova');
    session.compose('Say something.');

    const sent = session.send();

    stream.event({kind: 'state_changed', characterId: 'nova', state: 'ready'});
    await vi.waitFor(() => {
      expect(daemon.client.history).toHaveBeenCalledTimes(2);
    });
    daemon.post.resolve({
      status: 'refused',
      reason: 'line_not_translated',
      message:
        'Your message did not reach Nova, because it could not be put into her language: No translations today.',
    });
    await sent;

    expect(daemon.client.deliver).toHaveBeenCalledOnce();
  });
});
