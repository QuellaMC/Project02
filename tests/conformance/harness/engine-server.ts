import {createServer} from 'node:http';
import {text} from 'node:stream/consumers';

import {servedOnLoopback} from './server.ts';
import {observed} from './wait.ts';

/**
 * An OpenAI-wire model and embedder on loopback for the embedded engine:
 * every extraction finds `memory`, and every text embeds as the counts of
 * its letters.
 */
export async function startEngineServer(memory: string) {
  const paths = observed<string>();
  const server = createServer((request, response) => {
    void text(request).then(body => {
      const path = request.url ?? '';
      const answer = path.endsWith('/embeddings')
        ? {
            data: [
              {
                embedding: letterCounts(
                  (JSON.parse(body) as {readonly input: string}).input,
                ),
              },
            ],
          }
        : {
            choices: [
              {
                index: 0,
                finish_reason: 'stop',
                message: {
                  role: 'assistant',
                  content: JSON.stringify({memory: [{id: '0', text: memory}]}),
                },
              },
            ],
          };

      paths.add(path);
      response
        .writeHead(200, {'content-type': 'application/json'})
        .end(JSON.stringify(answer));
    });
  });
  const port = await servedOnLoopback(server);

  return {
    baseUrl: `http://127.0.0.1:${String(port)}`,
    /** Settles once the model was asked for `count` extractions. */
    extracted: (count: number) =>
      paths.until(`${String(count)} extractions`, asked =>
        asked.filter(path => path.endsWith('/chat/completions')).length >= count
          ? true
          : undefined,
      ),
  };
}

/** A text as the counts of its letters, a to z, and of everything else. */
function letterCounts(words: string): number[] {
  const counts = Array.from({length: 27}, () => 0);

  for (const character of words.toLowerCase()) {
    const letter = 'abcdefghijklmnopqrstuvwxyz'.indexOf(character);
    const at = letter === -1 ? 26 : letter;

    counts[at] = (counts[at] ?? 0) + 1;
  }

  return counts;
}
