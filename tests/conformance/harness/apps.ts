import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';

import type {CatalogServer} from './catalog-server.ts';

export type App = {
  readonly manifest: {
    readonly id: string;
    readonly name: string;
    readonly summary: string;
    readonly version: string;
    readonly icon: string;
    readonly tint: string;
    readonly wakes: boolean;
    readonly reaches?: readonly string[];
    readonly account?: string;
    readonly views: readonly object[];
    readonly opensOn: string;
    readonly actions: readonly object[];
  };
  readonly script: string;
};

export type Kept = {
  readonly manifest: Pick<
    App['manifest'],
    | 'id'
    | 'name'
    | 'summary'
    | 'version'
    | 'icon'
    | 'tint'
    | 'wakes'
    | 'reaches'
    | 'account'
  >;
  readonly file: string;
};

export const reminders: App = {
  manifest: {
    id: 'reminders',
    name: 'Reminders',
    summary: 'Things to do, on a day and time',
    version: '1.0.0',
    icon: 'list',
    tint: 'orange',
    wakes: true,
    views: [{id: 'all', title: 'All', icon: 'list'}],
    opensOn: 'all',
    actions: [
      {
        name: 'add',
        description: 'Add a reminder.',
        did: 'Added a reminder',
        view: 'all',
        input: {
          type: 'object',
          properties: {title: {type: 'string'}},
          required: ['title'],
          additionalProperties: false,
        },
      },
    ],
  },
  script: `export function screen() {
  const kept = phone.storage.get('reminders') ?? [];

  return {items: kept.length === 0
    ? [{kind: 'text', text: 'No Reminders'}]
    : [{kind: 'list', rows: kept.map((title) => ({title}))}]};
}

export function add({title}) {
  phone.storage.set('reminders', [...(phone.storage.get('reminders') ?? []), title]);

  return {title};
}`,
};

export const lookup: App = {
  manifest: {
    id: 'lookup',
    name: 'Lookup',
    summary: 'Looks things up',
    version: '1.0.0',
    icon: 'globe',
    tint: 'blue',
    wakes: false,
    reaches: ['api.tavily.com', 'api.open-meteo.com'],
    account: 'tavily',
    views: [{id: 'found', title: 'Found', icon: 'globe'}],
    opensOn: 'found',
    actions: [
      {
        name: 'fetch_all',
        description: 'Make these requests.',
        did: 'Looked things up',
        view: 'found',
        input: {
          type: 'object',
          properties: {requests: {type: 'array'}},
          required: ['requests'],
          additionalProperties: false,
        },
      },
    ],
  },
  script: `export function screen() {
  let tried = 'reached';

  try {
    phone.net.fetch({url: 'https://api.open-meteo.com/v1/forecast'});
  } catch (error) {
    tried = String(error);
  }

  return {items: [
    {kind: 'text', text: phone.storage.get('found') ?? 'Nothing yet'},
    {kind: 'text', text: tried},
  ]};
}

export function fetch_all({requests}) {
  const came = requests.map((request) => {
    try {
      return phone.net.fetch(request);
    } catch (error) {
      if (error.name !== 'Error') {
        throw error;
      }

      return {error: error.message};
    }
  });

  phone.storage.set('found', JSON.stringify(came));

  return came;
}`,
};

export const asker: App = {
  manifest: {
    id: 'asker',
    name: 'Asker',
    summary: 'Asks a stronger model',
    version: '1.0.0',
    icon: 'bulb',
    tint: 'indigo',
    wakes: false,
    account: 'chatgpt',
    views: [{id: 'asked', title: 'Asked', icon: 'bulb'}],
    opensOn: 'asked',
    actions: [
      {
        name: 'ask',
        description: 'Ask a question.',
        did: 'Asked a question',
        view: 'asked',
        input: {
          type: 'object',
          properties: {question: {type: 'string'}},
          required: ['question'],
          additionalProperties: false,
        },
      },
    ],
  },
  script: `export function screen() {
  const asked = phone.storage.get('asked') ?? [];

  return {items: asked.length === 0
    ? [{kind: 'text', text: 'Nothing yet'}]
    : asked.flatMap(({question, answer}) => [
      {kind: 'bubble', from: 'her', text: question},
      {kind: 'bubble', from: 'them', text: answer},
    ])};
}

export function ask({question}) {
  let came;

  try {
    came = phone.ai.ask({instructions: 'Answer in one sentence.', input: question});
  } catch (error) {
    if (error.name !== 'Error') {
      throw error;
    }

    came = {error: error.message};
  }

  const asked = phone.storage.get('asked') ?? [];

  phone.storage.set('asked', [...asked, {question, answer: came.text ?? came.error}].slice(-10));

  return came;
}`,
};

export const sampler: App = {
  manifest: {
    id: 'sampler',
    name: 'Sampler',
    summary: 'One of every piece',
    version: '1.0.0',
    icon: 'grid',
    tint: 'blue',
    wakes: false,
    views: [{id: 'all', title: 'All', icon: 'grid'}],
    opensOn: 'all',
    actions: [],
  },
  script: `export function screen() {
  return {items: [
    {kind: 'glance', title: 'Seattle', text: '12°', caption: 'Light Rain', detail: 'H: 14° L: 8°'},
    {kind: 'strip', cells: [
      {label: 'Now', value: '12°'},
      {label: '10AM', value: '12°'},
      {label: '11AM', value: '13°'},
      {label: '12PM', value: '14°'},
      {label: '1PM', value: '14°'},
      {label: '2PM', value: '13°'},
    ]},
    {kind: 'ranges', rows: [
      {label: 'Wed', low: '8°', high: '14°', from: 33, to: 100},
      {label: 'Thu', low: '7°', high: '12°', from: 22, to: 78},
      {label: 'Sat', low: '5°', high: '10°', from: 0, to: 56},
    ]},
    {kind: 'note', text: 'Weather data by Open-Meteo.com'},
    {kind: 'field', text: 'how long to steep green tea', icon: 'magnifier'},
    {kind: 'list', rows: [
      {caption: 'teaguide.example', title: 'Green tea brewing guide',
       subtitle: 'Steep green tea for two to three minutes in water at about 80°C.',
       url: 'https://teaguide.example/green-tea'},
      {caption: 'kitchennotes.example', title: 'Why green tea turns bitter',
       subtitle: 'Water that is too hot and a long steep draw out tannins.',
       url: 'http://kitchennotes.example/bitter'},
    ]},
  ]};
}`,
};

export const chatgpt: Kept = {
  manifest: {
    id: 'chatgpt',
    name: 'ChatGPT',
    summary: 'Ask ChatGPT a question',
    version: '1.0.1',
    icon: 'bulb',
    tint: 'indigo',
    wakes: false,
    account: 'chatgpt',
  },
  file: readFileSync(
    new URL('../../../crates/p02-phone/catalog/chatgpt.js', import.meta.url),
    'utf8',
  ),
};

export function quiet(id: string, name: string, version: string): App {
  return {
    manifest: {
      id,
      name,
      summary: `${name}, quietly`,
      version,
      icon: 'doc',
      tint: 'gray',
      wakes: false,
      views: [{id: 'all', title: 'All', icon: 'doc'}],
      opensOn: 'all',
      actions: [],
    },
    script: `export function screen() { return {items: [{kind: 'text', text: 'No ${name}'}]}; }`,
  };
}

export function at(app: App, version: string): App {
  return {...app, manifest: {...app.manifest, version}};
}

export function fileOf(app: App | Kept): string {
  return 'file' in app
    ? app.file
    : `export const manifest = ${JSON.stringify({format: 'project02.app.v1', ...app.manifest})};\n\n${app.script}\n`;
}

export function entryOf(app: App | Kept, listed = fileOf(app)): object {
  const {id, name, summary, icon, tint, version, wakes, reaches, account} =
    app.manifest;

  return {
    id,
    name,
    summary,
    icon,
    tint,
    version,
    changes: 'The first version.',
    wakes,
    reaches,
    account,
    sha256: createHash('sha256').update(listed).digest('hex'),
  };
}

export function publish(
  catalog: CatalogServer,
  ...apps: readonly (readonly [App | Kept, object?])[]
): void {
  catalog.publish(
    'catalog.json',
    JSON.stringify({
      format: 'project02.catalog.v1',
      apps: apps.map(([app, entry]) => entry ?? entryOf(app)),
    }),
  );

  for (const [app] of apps) {
    catalog.publish(
      `apps/${app.manifest.id}/${app.manifest.version}.js`,
      fileOf(app),
    );
  }
}
