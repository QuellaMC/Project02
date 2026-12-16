import {describe, expect, it} from 'vitest';

import type {GatewayEvent} from '@project02/wire/contract';
import {notificationFor} from './notifications.ts';

const conversationId = 'conv-1';
/** When every message of these tests was sent: the rule does not read it. */
const sentAt = '2026-11-24T10:00:00.000Z';

function hers(
  messageId: string,
  text: string,
  translation?: string,
  notify = true,
): GatewayEvent {
  return {
    kind: 'chat_message',
    conversationId,
    message: {
      messageId,
      role: 'character',
      speakerId: 'mira',
      speakerName: 'Mira',
      text,
      ...(translation === undefined ? {} : {translation}),
      sentAt,
      app: notify ? 'messages' : 'telegram',
    },
    notify,
  };
}

describe('when the desktop app shows a notification', () => {
  it("shows one for a message the daemon asks to announce while the window does not have the focus, with her name and her words whole, in the person's language when it carries them so, and only once", () => {
    const words = Array.from(
      {length: 12},
      (_, at) => `Line ${String(at + 1)} of what I wanted to tell you.`,
    ).join(' ');
    const first = notificationFor(new Set(), hers('m1', words), false);
    const notified = first?.notified ?? new Set();

    expect(first?.notification).toEqual({title: 'Mira', body: words});
    expect(notificationFor(notified, hers('m1', words), false)).toBeUndefined();
    expect(
      notificationFor(notified, hers('m2', 'Still up?'), false)?.notification,
    ).toEqual({title: 'Mira', body: 'Still up?'});
    expect(
      notificationFor(
        notified,
        hers('m3', 'まだ起きてる？', 'Still up?'),
        false,
      )?.notification,
    ).toEqual({title: 'Mira', body: 'Still up?'});
  });

  it('shows none for her message while the window has the focus, nor for one the daemon does not ask to announce, her writing, or how her turn ended', () => {
    const quiet: readonly (readonly [GatewayEvent, boolean])[] = [
      [hers('m1', 'Hello.'), true],
      [hers('m2', 'Hello on Telegram.', undefined, false), false],
      [
        {
          kind: 'turn_running',
          characterId: 'mira',
          conversationId,
          source: 'web',
          clientMessageId: 'line-1',
          writing: true,
          phoning: false,
        },
        false,
      ],
      [
        {
          kind: 'turn_completed',
          characterId: 'mira',
          conversationId,
          source: 'web',
          clientMessageId: 'line-1',
          status: 'completed',
        },
        false,
      ],
    ];

    for (const [event, focused] of quiet) {
      expect(notificationFor(new Set(), event, focused)).toBeUndefined();
    }
  });
});
