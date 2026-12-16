import {
  gatewayProtocolVersion,
  type CharacterSummary,
  type ConfigView,
  type GatewayHealth,
  type GatewayReady,
} from '@project02/wire/contract';
import type {Settings} from './store.ts';

export function character(
  id: string,
  displayName: string,
  more: Partial<CharacterSummary> = {},
): CharacterSummary {
  return {
    id,
    displayName,
    enabled: true,
    builtIn: true,
    state: 'ready',
    ...more,
  };
}

export function health(
  ...characters: readonly CharacterSummary[]
): GatewayHealth {
  return {
    protocolVersion: gatewayProtocolVersion,
    homeRoot: '/home/person/.project02',
    userDisplayName: 'Sam',
    config: {diagnostics: []},
    packages: {diagnostics: []},
    characters,
    connectors: [],
    accounts: [],
    chatgpt: {state: 'signed_out'},
  };
}

export function ready(
  said: GatewayHealth,
  more: Partial<GatewayReady> = {},
): GatewayReady {
  return {
    protocolVersion: gatewayProtocolVersion,
    health: said,
    confirmations: [],
    pairings: [],
    turns: [],
    chats: [],
    ...more,
  };
}

export const openaiModels = {
  'gpt-6-astra': 'GPT-6 Astra',
  'gpt-6.1-sol': 'GPT-6.1 Sol',
  'gpt-6.1-terra': 'GPT-6.1 Terra',
  'gpt-6-luna': 'GPT-6 Luna',
};

export function settingsOf(
  views: Readonly<Record<string, ConfigView>>,
  edits: Readonly<Record<string, string>> = {},
): Settings {
  return {
    screen: {kind: 'window', page: {kind: 'you'}},
    views: new Map(Object.entries(views)),
    edits: new Map(Object.entries(edits)),
    problems: new Map(),
    phones: new Map(),
    catalogs: new Map(),
    needs: new Map(),
    worlds: new Map(),
  };
}
