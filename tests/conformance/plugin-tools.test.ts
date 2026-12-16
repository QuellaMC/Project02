import {join} from 'node:path';

import {expect, it} from 'vitest';

import {startDaemon} from './harness/daemon.ts';
import {configJson, createHome, snapshot} from './harness/home.ts';
import {
  calling,
  messagesOf,
  reply,
  startModelServer,
  toolResults,
} from './harness/model-server.ts';
import {converse, wireOf} from './harness/wire.ts';

it('plugins.character-state-patch: a state patch in her own words shows in her next prompt as she wrote it, after a restart too, while one its input schema refuses never reaches the plugin: the model is told which field, the turn goes on to its reply, and her state stays as it was', async () => {
  const model = await startModelServer();
  const home = createHome({
    'config.json': configJson({project02: model.settings}),
  });
  const daemon = await startDaemon(home);
  const say = await converse(wireOf(daemon), 'mira');
  const state = join(
    home,
    'character-data',
    'mira',
    'plugin-data',
    'character-state',
  );

  model.answer(
    calling(['character_state_patch', {mood: 'a little homesick'}]),
    reply('A little homesick.'),
  );
  await say('How do you feel?', 'homesick');

  const kept = snapshot(state);

  model.answer(
    calling([
      'character_state_patch',
      {mood: 'furious, and I want everyone to know it right now'},
    ]),
    reply('Hm.'),
    reply('Still homesick.'),
  );
  expect(await say('Be angry.', 'angry')).toMatchObject({
    status: 'completed',
    messages: [{}, {text: 'Hm.'}],
  });
  expect(toolResults(model.requests.at(-1)).at(-1)).toMatchObject({
    status: 'rejected',
    reason: 'invalid_input',
    message: expect.stringContaining('"mood"') as string,
  });
  expect(snapshot(state)).toEqual(kept);
  daemon.signal('SIGINT');
  await daemon.exit();

  const again = await converse(wireOf(await startDaemon(home)), 'mira');

  await again('How are you?', 'how');
  expect(
    messagesOf(model.requests.at(-1)).some(
      message =>
        message.role === 'system' &&
        /You last noted how you felt, [a-z0-9 ]+: "a little homesick"\./.test(
          message.content ?? '',
        ),
    ),
  ).toBe(true);
});
