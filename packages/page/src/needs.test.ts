import {describe, expect, it} from 'vitest';

import type {
  GatewayEvent,
  GatewayHealth,
  Need,
  NeedsOutcome,
  WorldCharacter,
} from '@project02/wire/contract';
import {
  needsAgain,
  needsChanged,
  needsCharacterOf,
  needsRead,
  needsShown,
  type HerNeeds,
} from './needs.ts';
import {settingsOpened} from './settings.ts';
import {initialState, type SettingsPage, type WebState} from './store.ts';
import type {Clock} from './thread-layout.ts';

/** Health with nobody in it: what health says is no matter to her needs, only that it changed. */
const emptyHealth: GatewayHealth = {
  protocolVersion: 21,
  homeRoot: '/home/person/.project02',
  userDisplayName: 'Sam',
  config: {diagnostics: []},
  packages: {diagnostics: []},
  characters: [],
  connectors: [],
  accounts: [],
  chatgpt: {state: 'signed_out'},
};

/** The moment the tests call now: Monday, December 7, 2026, at 10:40 AM in London. */
const london: Clock = {
  now: Date.parse('2026-12-07T10:40:00.000Z'),
  locale: 'en-US',
  timeZone: 'Europe/London',
};

function need(
  id: string,
  name: string,
  strength: number,
  step: string,
  more: Partial<Need> = {},
): Need {
  return {
    id,
    name,
    grows: `Gets ${name}`,
    icon: 'grid',
    tint: 'gray',
    strength,
    step,
    speed: 'normally',
    ...more,
  };
}

/** Mira by the lake since 9:30 today. */
const mira: WorldCharacter = {
  id: 'mira',
  displayName: 'Mira',
  place: 'lake',
  since: '2026-12-07T09:30:00.000Z',
};

/** Her needs on, two of them, one felt and one quiet, as the daemon says them. */
const hers: HerNeeds = {
  status: 'ok',
  on: true,
  her: mira,
  where: {text: 'The Lake'},
  needs: [
    need('hunger', 'Hunger', 47, 'a_little', {
      grows: 'Gets Hungry',
      icon: 'fork',
      tint: 'orange',
      speed: 'quickly',
    }),
    need('tiredness', 'Tiredness', 14, 'quiet', {grows: 'Gets Tired'}),
  ],
  steps: [
    {id: 'quiet', name: 'Quiet', from: 0},
    {id: 'a_little', name: 'A Little', from: 40},
    {id: 'strong', name: 'Strong', from: 65},
    {id: 'very_strong', name: 'Very Strong', from: 85},
  ],
  speeds: [
    {id: 'slowly', name: 'Slowly'},
    {id: 'normally', name: 'Normally'},
  ],
};

/** The window open on Mira's Needs page, her needs as `read`. */
function needsPage(read: NeedsOutcome = hers): WebState {
  return needsRead(
    settingsOpened(initialState, {kind: 'needs', characterId: 'mira'}),
    'mira',
    read,
  );
}

function heldOf(state: WebState): NeedsOutcome | undefined {
  return state.settings?.needs.get('mira');
}

describe('her needs in the settings window', () => {
  it('are read by her page and her Needs page, and again on any world changing, health changing, or a turn of hers beginning or ending', () => {
    const turn = (characterId: string): GatewayEvent => ({
      kind: 'turn_completed',
      characterId,
      conversationId: 'conv-1',
      status: 'completed',
    });
    const pages: readonly (SettingsPage | undefined)[] = [
      {kind: 'character', characterId: 'mira'},
      {kind: 'remove', characterId: 'mira'},
      {kind: 'needs', characterId: 'mira'},
      {kind: 'translation-notes', characterId: 'mira'},
      {kind: 'you'},
      undefined,
    ];
    const events: readonly GatewayEvent[] = [
      {kind: 'world_changed', world: 'the-yard'},
      {kind: 'health_changed', health: emptyHealth},
      turn('mira'),
      turn('nova'),
      {
        kind: 'turn_running',
        characterId: 'mira',
        conversationId: 'conv-1',
        writing: true,
      },
      {kind: 'phone_changed', characterId: 'mira'},
    ];

    expect(pages.map(page => needsCharacterOf(page))).toEqual([
      'mira',
      'mira',
      'mira',
      undefined,
      undefined,
      undefined,
    ]);
    expect(events.map(event => needsAgain('mira', event))).toEqual([
      true,
      true,
      true,
      false,
      true,
      false,
    ]);
  });

  it('keep what a read found, show the switch and a speed the person chose at once, and change nothing they cannot', () => {
    const refused: NeedsOutcome = {
      status: 'refused',
      reason: 'no_needs',
      message: 'She has no needs.',
    };
    const page = needsPage();

    expect(heldOf(page)).toBe(hers);
    expect(needsRead(initialState, 'mira', hers)).toBe(initialState);
    expect(heldOf(needsChanged(page, 'mira', {on: false}))).toMatchObject({
      on: false,
    });
    expect(
      heldOf(needsChanged(page, 'mira', {need: 'tiredness', speed: 'slowly'})),
    ).toMatchObject({
      needs: [
        {id: 'hunger', speed: 'quickly'},
        {id: 'tiredness', speed: 'slowly'},
      ],
    });
    expect(needsChanged(needsPage(refused), 'mira', {on: false})).toEqual(
      needsPage(refused),
    );
  });

  it("show where she is and what she is doing, in the person's words where they have them, or that she sleeps, since when it began; each need with its step's word, felt past the first step; a break where each step but the first begins; and the speeds by name", () => {
    const fishing = {
      ...hers,
      her: {
        ...mira,
        doing: {
          what: {text: '釣り', translation: 'fishing'},
          since: '2026-12-07T09:35:00.000Z',
        },
      },
      where: {text: '湖'},
    };
    const asleep = {
      ...hers,
      her: {...mira, asleepSince: '2026-12-06T23:10:00.000Z'},
    };
    const shown = needsShown(hers, london);

    expect(shown.herNow).toEqual({
      id: 'mira',
      name: 'Mira',
      where: [{text: 'At '}, {text: 'The Lake'}],
      since: 'since 9:30 AM',
    });
    expect(needsShown(fishing, london, 'ja').herNow).toMatchObject({
      where: [{text: 'Fishing'}, {text: ' at '}, {text: '湖', lang: 'ja'}],
      since: 'since 9:35 AM',
    });
    expect(needsShown(asleep, london).herNow).toMatchObject({
      where: [{text: 'Asleep at '}, {text: 'The Lake'}],
      since: 'since Yesterday',
    });
    expect(
      shown.needs.map(({id, strength, word, felt}) => ({
        id,
        strength,
        word,
        felt,
      })),
    ).toEqual([
      {id: 'hunger', strength: 47, word: 'A Little', felt: true},
      {id: 'tiredness', strength: 14, word: 'Quiet', felt: false},
    ]);
    expect(shown.breaks).toEqual([40, 65, 85]);
    expect(shown.speeds).toEqual([
      {value: 'slowly', label: 'Slowly'},
      {value: 'normally', label: 'Normally'},
    ]);
    expect(needsShown({...hers, on: false}, london).on).toBe(false);
  });
});
