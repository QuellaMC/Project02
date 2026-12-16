import {expect, it} from 'vitest';

import {startDaemon, type Daemon} from './harness/daemon.ts';
import {frameOf, openEvents, type Frame} from './harness/events.ts';
import {createHome} from './harness/home.ts';
import {conversationOf, converse, wireOf} from './harness/wire.ts';

const fixedReplies = {PROJECT02_TEST_PROVIDER: 'deterministic'};
const hers = frameOf('chat_message', {message: {role: 'character'}});

async function stop(daemon: Daemon): Promise<void> {
  daemon.signal('SIGINT');
  await daemon.exit();
}

function dataOf(frame: Frame): unknown {
  return JSON.parse(frame.data ?? '');
}

it('chats.mute: while the person has muted her chat, her message comes with notify false, and with notify true once they unmute it; chat_changed says each change of their setting, and ready says it after a restart', async () => {
  const home = createHome();
  const daemon = await startDaemon(home, fixedReplies);
  const wire = wireOf(daemon);
  const say = await converse(wire, 'mira');
  const {conversationId} = await conversationOf(wire, 'mira');
  const events = await openEvents(daemon);
  const changed = (notifications: boolean) =>
    frameOf('chat_changed', {chat: {conversationId, notifications}});

  await expect(
    wire.notifications(conversationId, false),
  ).resolves.toMatchObject({
    status: 'ok',
    chat: {conversationId, notifications: false},
  });
  await events.next(changed(false));
  await say('Hello there.', 'muted');
  expect(dataOf(await events.next(hers))).toMatchObject({notify: false});

  await wire.notifications(conversationId, true);
  await events.next(changed(true));
  await say('Still there?', 'unmuted');
  expect(dataOf(await events.next(hers))).toMatchObject({notify: true});

  await wire.notifications(conversationId, false);
  await events.next(changed(false));
  await stop(daemon);

  const again = await openEvents(await startDaemon(home, fixedReplies));

  expect(dataOf(await again.next(frameOf('ready')))).toMatchObject({
    chats: [{conversationId, notifications: false}],
  });
});
