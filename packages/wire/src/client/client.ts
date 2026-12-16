import {
  gatewayLoopbackHostnames,
  gatewayProtocolVersion,
  type AddCharacterOutcome,
  type Answer,
  type AnswerBody,
  type AnswerOutcome,
  type AppInstallOutcome,
  type AppPreviewOutcome,
  type AppRemoveOutcome,
  type AppSignInBody,
  type AppSignInOutcome,
  type AppWakeBody,
  type AppWakeOutcome,
  type CharacterPreviewOutcome,
  type ChatgptOutcome,
  type ClientStamp,
  type ConfigChange,
  type ConfigChangeOutcome,
  type ConfigTarget,
  type ConfigView,
  type ConnectorConfigView,
  type GatewayReady,
  type GatewayEvent,
  type GatewayHealth,
  type GatewayMessage,
  type HistoryOutcome,
  type LeaveThingBody,
  type LeaveThingOutcome,
  type NeedsOutcome,
  type NotificationsBody,
  type NotificationsOutcome,
  type OpenConversationBody,
  type OpenOutcome,
  type PairingRequest,
  type PairingRequestBody,
  type PairingRequestOutcome,
  type PairingSettleOutcome,
  type PairingSubject,
  type PendingConfirmation,
  type PhoneOutcome,
  type PluginAddOutcome,
  type PluginPreviewOutcome,
  type PluginRemoveOutcome,
  type PluginWakeBody,
  type PluginWakeOutcome,
  type PortraitOutcome,
  type ReadBody,
  type ReadOutcome,
  type RemoveCharacterOutcome,
  type RemovePlaceOutcome,
  type RemoveThingOutcome,
  type ScreenOutcome,
  type SetNeedSpeedBody,
  type StartOutcome,
  type StoreOutcome,
  type SubmitOutcome,
  type SwitchNeedsBody,
  type WorldOutcome,
} from '../contract/index.ts';
import {createSseFrameSplitter} from './sse.ts';

/**
 * Which page of a conversation's scrollback to read: the cursor a previous
 * page returned, for the messages before it, and how many, 1 to 500, 100
 * unless given. The query carries both as text, which the daemon judges.
 */
export type HistoryPage = {
  readonly before?: string;
  readonly limit?: string | number;
};

export type GatewayClientOptions =
  | {
      /** The line `serve` prints: `http://127.0.0.1:<port>/#token=<token>`. */
      readonly url: string;
    }
  | {readonly baseUrl: string; readonly token: string};

/** Cancels a verb's request: its socket is destroyed and the call rejects. */
export type GatewayCallOptions = {
  readonly signal?: AbortSignal;
};

export type GatewayEventsOptions = {
  readonly signal: AbortSignal;
  /**
   * Runs on every `ready` frame with the daemon's snapshot at that moment.
   * The stream waits for a returned promise, so whatever the caller
   * installs from it is in place before any event that followed the
   * handshake is handed on — and a bootstrap that fails ends the stream
   * with its error.
   */
  readonly onReady?: (info: {
    readonly reconnected: boolean;
    readonly snapshot: GatewayReady;
  }) => void | Promise<void>;
  /**
   * Runs when the stream ends before the caller aborts it — the daemon
   * down, stopping, or gone from its socket — and a reconnect is coming;
   * the next `ready` or `resumed` says it is back.
   */
  readonly onLost?: () => void;
  /**
   * Runs when a reconnect resumed the stream: the daemon still held the
   * frame this client last applied, so what follows is exactly what it
   * missed, in order, and nothing is installed.
   */
  readonly onResumed?: () => void;
  /** The pause before reconnecting after the stream ends. */
  readonly retryMs?: number;
  /** Names this client as a connector's process, so the daemon's health says it is on the stream. */
  readonly connector?: string;
};

/**
 * The gateway's verbs from the far side of the socket, in Node and in a
 * browser tab alike. Domain outcomes come back as they are; a transport
 * failure is a `GatewayClientError`.
 */
export type GatewayClient = {
  readonly baseUrl: string;
  health(options?: GatewayCallOptions): Promise<GatewayHealth>;
  startCharacter(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<StartOutcome>;
  /**
   * Who a character file holds and what adding her would do; nothing is
   * written. `file` is the file's bytes, sent as they are.
   */
  previewCharacter(
    file: Uint8Array<ArrayBuffer>,
    options?: GatewayCallOptions,
  ): Promise<CharacterPreviewOutcome>;
  /** Adds the character a file holds, or updates her; `file` as for a preview. */
  addCharacter(
    file: Uint8Array<ArrayBuffer>,
    options?: GatewayCallOptions,
  ): Promise<AddCharacterOutcome>;
  removeCharacter(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<RemoveCharacterOutcome>;
  /** Her portrait as her package holds it, or that she has none; health's `portrait` says when to read it again. */
  portrait(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<PortraitOutcome>;
  /** Her phone as it stands, whether she runs or not; `phone_changed` says when to read it again. */
  phone(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<PhoneOutcome>;
  /** One view of an app on her phone, as someone looking around it sees it; nothing of hers changes. */
  phoneScreen(
    characterId: string,
    appId: string,
    viewId: string,
    options?: GatewayCallOptions,
  ): Promise<ScreenOutcome>;
  /** The App Store's catalog read anew for the person to browse for her: each app as its page says it, with the version of it on her phone. */
  phoneStore(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<StoreOutcome>;
  /** Gives her an app of the App Store, judged as her own ask for it is; an older version on her phone is replaced, keeping what it keeps. */
  installApp(
    characterId: string,
    appId: string,
    options?: GatewayCallOptions,
  ): Promise<AppInstallOutcome>;
  /**
   * What an app's file would put on her phone; nothing is written. `file`
   * is the file's text, sent as it is.
   */
  previewApp(
    characterId: string,
    file: string,
    options?: GatewayCallOptions,
  ): Promise<AppPreviewOutcome>;
  /** Gives her the app a file holds, which nobody read; `file` as for a preview. */
  addApp(
    characterId: string,
    file: string,
    options?: GatewayCallOptions,
  ): Promise<AppInstallOutcome>;
  /** Removes an app from her phone, with what it kept and its rings. */
  removeApp(
    characterId: string,
    appId: string,
    options?: GatewayCallOptions,
  ): Promise<AppRemoveOutcome>;
  /** The person's say on whether an app on her phone may wake her. */
  letAppWake(
    characterId: string,
    appId: string,
    allowed: boolean,
    options?: GatewayCallOptions,
  ): Promise<AppWakeOutcome>;
  /**
   * The person's say on how an app on her phone that asks a model is
   * signed in: with a connection of theirs, asking a model it offers or
   * the one it starts with, or, with none named, signed out.
   */
  signInApp(
    characterId: string,
    appId: string,
    signIn: AppSignInBody,
    options?: GatewayCallOptions,
  ): Promise<AppSignInOutcome>;
  /** The world she lives in as it stands, whether she runs or not; `world_changed` naming it says when to read it again. */
  world(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<WorldOutcome>;
  /** Leaves her a thing in a place of her world, with the person's note when they write one, and for one of those living there when they say whom; nothing tells her, and whoever is next there finds it, told whom it is for. */
  leaveThing(
    characterId: string,
    thing: LeaveThingBody,
    options?: GatewayCallOptions,
  ): Promise<LeaveThingOutcome>;
  /** Removes a thing from her world by its id, whoever it is from. */
  removeThing(
    characterId: string,
    thingId: string,
    options?: GatewayCallOptions,
  ): Promise<RemoveThingOutcome>;
  /** Removes a place from her world by its id, with what is in it. */
  removePlace(
    characterId: string,
    placeId: string,
    options?: GatewayCallOptions,
  ): Promise<RemovePlaceOutcome>;
  /** The person's say on whether a plugin of her world may wake her. */
  letPluginWake(
    characterId: string,
    pluginId: string,
    allowed: boolean,
    options?: GatewayCallOptions,
  ): Promise<PluginWakeOutcome>;
  /**
   * What a plugin's file would add to her world; nothing is written.
   * `file` is the file's text, sent as it is.
   */
  previewPlugin(
    characterId: string,
    file: string,
    options?: GatewayCallOptions,
  ): Promise<PluginPreviewOutcome>;
  /** Adds the plugin a file holds, which nobody read, to her world, for everyone living there; `file` as for a preview. */
  addPlugin(
    characterId: string,
    file: string,
    options?: GatewayCallOptions,
  ): Promise<PluginAddOutcome>;
  /** Removes a plugin the person added from her world, with what it kept; the things it left stay, the world's own. */
  removePlugin(
    characterId: string,
    pluginId: string,
    options?: GatewayCallOptions,
  ): Promise<PluginRemoveOutcome>;
  /** Her needs as they stand, from her world whether she runs or not; `world_changed` naming her world says when to read them again. */
  needs(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<NeedsOutcome>;
  /** Switches her needs off, where they stand still, or on, where they go on from there; answers them as they then stand. */
  switchNeeds(
    characterId: string,
    on: boolean,
    options?: GatewayCallOptions,
  ): Promise<NeedsOutcome>;
  /** Sets the speed one of her needs grows at, by the ids of the need and of the speed; answers her needs as they then stand. */
  setNeedSpeed(
    characterId: string,
    needId: string,
    speed: string,
    options?: GatewayCallOptions,
  ): Promise<NeedsOutcome>;
  openDirectConversation(
    characterId: string,
    options?: GatewayCallOptions,
  ): Promise<OpenOutcome>;
  /**
   * Answers once the line is posted in its chat, as the message it
   * became, or refused; how her turn on it ends, the stream tells.
   */
  deliver(
    message: GatewayMessage,
    options?: GatewayCallOptions,
  ): Promise<SubmitOutcome>;
  history(
    conversationId: string,
    page?: HistoryPage,
    options?: GatewayCallOptions,
  ): Promise<HistoryOutcome>;
  /**
   * Says the person read a message of hers in a conversation, the newest
   * the chat showed them, which the chat keeps and her phone's Messages
   * shows; a read of an older one than it keeps changes nothing.
   */
  readHers(
    conversationId: string,
    messageId: string,
    options?: GatewayCallOptions,
  ): Promise<ReadOutcome>;
  setNotifications(
    conversationId: string,
    on: boolean,
    options?: GatewayCallOptions,
  ): Promise<NotificationsOutcome>;
  pendingConfirmations(
    options?: GatewayCallOptions,
  ): Promise<readonly PendingConfirmation[]>;
  answerConfirmation(
    id: string,
    decision: Answer,
    options?: GatewayCallOptions,
  ): Promise<AnswerOutcome>;
  configView(
    target: ConfigTarget,
    options?: GatewayCallOptions,
  ): Promise<ConfigView>;
  applyConfigChange(
    change: ConfigChange,
    options?: GatewayCallOptions,
  ): Promise<ConfigChangeOutcome>;
  connectorConfig(
    connectorId: string,
    options?: GatewayCallOptions,
  ): Promise<ConnectorConfigView>;
  requestPairing(
    connectorId: string,
    subject: PairingSubject,
    source: ClientStamp,
    options?: GatewayCallOptions,
  ): Promise<PairingRequestOutcome>;
  pendingPairings(
    options?: GatewayCallOptions,
  ): Promise<readonly PairingRequest[]>;
  settlePairing(
    code: string,
    decision: Answer,
    options?: GatewayCallOptions,
  ): Promise<PairingSettleOutcome>;
  /**
   * Starts signing the home in to a ChatGPT plan: OpenAI gives a code the
   * person approves on its page, and the daemon waits for that in place of
   * any wait before. Health says the sign-in from then on.
   */
  startChatgptSignIn(options?: GatewayCallOptions): Promise<ChatgptOutcome>;
  /** Calls off the wait for the person's approval; the home keeps what it held. */
  cancelChatgptSignIn(options?: GatewayCallOptions): Promise<ChatgptOutcome>;
  /** Signs the home out of its ChatGPT plan: its tokens leave the home. */
  signOutOfChatgpt(options?: GatewayCallOptions): Promise<ChatgptOutcome>;
  /**
   * Follows the event stream until the signal aborts, reconnecting after
   * the daemon closes it with the id of the last frame it handed on, so a
   * daemon that still holds that frame resumes the stream instead of
   * starting it over. A refused token or a wrong protocol rejects; a
   * daemon that is down or stopping is waited for.
   */
  events(
    listener: (event: GatewayEvent) => void,
    options: GatewayEventsOptions,
  ): Promise<void>;
};

/** The daemon answered with an error envelope, or could not be reached. */
export class GatewayClientError extends Error {
  /** The HTTP status, or 0 when no response arrived. */
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = 'GatewayClientError';
    this.status = status;
    this.code = code;
  }
}

const defaultRetryMs = 1_000;
/** A character file is her folder zipped or her descriptor alone, which the daemon tells apart. */
const characterFileType = 'application/octet-stream';
/** An app's one file, and a world plugin's, is a JavaScript module. */
const scriptFileType = 'text/javascript';
/** Every kind of event the contract declares: one it adds fails to compile here until it is named. */
const eventKinds: Readonly<Record<GatewayEvent['kind'], true>> = {
  chat_message: true,
  chat_read: true,
  chat_changed: true,
  turn_progress: true,
  turn_running: true,
  turn_completed: true,
  confirmation_requested: true,
  confirmation_settled: true,
  pairing_requested: true,
  pairing_settled: true,
  state_changed: true,
  health_changed: true,
  maintenance_failed: true,
  phone_changed: true,
  world_changed: true,
};

export function createGatewayClient(
  options: GatewayClientOptions,
): GatewayClient {
  const {baseUrl, token} = resolveOptions(options);
  const guardedFetch = createGuardedFetch(fetch);
  const headers = {authorization: `Bearer ${token}`};
  const route = createRoutes(baseUrl, headers, guardedFetch);

  // The routes, one per verb: each its method and path, the body the
  // daemon reads and the outcome it answers under 200.
  const client: GatewayClient = {
    baseUrl,
    async health(callOptions) {
      const health = await route.get<GatewayHealth>('/api/health', callOptions);

      // Typed as this build's version; another daemon build answers here.
      assertProtocol(health);

      return health;
    },
    startCharacter: (characterId, callOptions) =>
      route.post<StartOutcome>(
        `/api/characters/${segment(characterId)}/start`,
        undefined,
        callOptions,
      ),
    previewCharacter: (file, callOptions) =>
      route.postFile<CharacterPreviewOutcome>(
        '/api/character-preview',
        {body: file, type: characterFileType},
        callOptions,
      ),
    addCharacter: (file, callOptions) =>
      route.postFile<AddCharacterOutcome>(
        '/api/characters',
        {body: file, type: characterFileType},
        callOptions,
      ),
    removeCharacter: (characterId, callOptions) =>
      route.delete<RemoveCharacterOutcome>(
        `/api/characters/${segment(characterId)}`,
        callOptions,
      ),
    portrait: (characterId, callOptions) =>
      route.get<PortraitOutcome>(
        `/api/characters/${segment(characterId)}/portrait`,
        callOptions,
      ),
    phone: (characterId, callOptions) =>
      route.get<PhoneOutcome>(
        `/api/characters/${segment(characterId)}/phone`,
        callOptions,
      ),
    phoneScreen: (characterId, appId, viewId, callOptions) =>
      route.get<ScreenOutcome>(
        `/api/characters/${segment(characterId)}/phone/apps/${segment(appId)}/views/${segment(viewId)}`,
        callOptions,
      ),
    phoneStore: (characterId, callOptions) =>
      route.get<StoreOutcome>(
        `/api/characters/${segment(characterId)}/phone/store`,
        callOptions,
      ),
    installApp: (characterId, appId, callOptions) =>
      route.post<AppInstallOutcome>(
        `/api/characters/${segment(characterId)}/phone/apps/${segment(appId)}`,
        undefined,
        callOptions,
      ),
    previewApp: (characterId, file, callOptions) =>
      route.postFile<AppPreviewOutcome>(
        `/api/characters/${segment(characterId)}/phone/app-preview`,
        {body: file, type: scriptFileType},
        callOptions,
      ),
    addApp: (characterId, file, callOptions) =>
      route.postFile<AppInstallOutcome>(
        `/api/characters/${segment(characterId)}/phone/apps`,
        {body: file, type: scriptFileType},
        callOptions,
      ),
    removeApp: (characterId, appId, callOptions) =>
      route.delete<AppRemoveOutcome>(
        `/api/characters/${segment(characterId)}/phone/apps/${segment(appId)}`,
        callOptions,
      ),
    letAppWake: (characterId, appId, allowed, callOptions) =>
      route.post<AppWakeOutcome>(
        `/api/characters/${segment(characterId)}/phone/apps/${segment(appId)}/wake`,
        {allowed} satisfies AppWakeBody,
        callOptions,
      ),
    signInApp: (characterId, appId, signIn, callOptions) =>
      route.post<AppSignInOutcome>(
        `/api/characters/${segment(characterId)}/phone/apps/${segment(appId)}/sign-in`,
        signIn,
        callOptions,
      ),
    ...worldRoutes(route),
    openDirectConversation: (characterId, callOptions) =>
      route.post<OpenOutcome>(
        '/api/conversations/open',
        {characterId} satisfies OpenConversationBody,
        callOptions,
      ),
    deliver: (message, callOptions) =>
      route.post<SubmitOutcome>('/api/turns', message, callOptions),
    history: (conversationId, page = {}, callOptions) =>
      route.get<HistoryOutcome>(
        `/api/conversations/${segment(conversationId)}/messages${query({
          before: page.before,
          limit: page.limit === undefined ? undefined : String(page.limit),
        })}`,
        callOptions,
      ),
    readHers: (conversationId, messageId, callOptions) =>
      route.post<ReadOutcome>(
        `/api/conversations/${segment(conversationId)}/read`,
        {messageId} satisfies ReadBody,
        callOptions,
      ),
    setNotifications: (conversationId, on, callOptions) =>
      route.post<NotificationsOutcome>(
        `/api/conversations/${segment(conversationId)}/notifications`,
        {on} satisfies NotificationsBody,
        callOptions,
      ),
    pendingConfirmations: callOptions =>
      route.get<PendingConfirmation[]>('/api/confirmations', callOptions),
    answerConfirmation: (id, decision, callOptions) =>
      route.post<AnswerOutcome>(
        `/api/confirmations/${segment(id)}`,
        {decision} satisfies AnswerBody,
        callOptions,
      ),
    configView: (target, callOptions) =>
      route.get<ConfigView>(
        `/api/config${query(
          target.scope === 'global'
            ? {scope: 'global'}
            : {scope: 'character', characterId: target.characterId},
        )}`,
        callOptions,
      ),
    applyConfigChange: (change, callOptions) =>
      route.post<ConfigChangeOutcome>('/api/config', change, callOptions),
    connectorConfig: (connectorId, callOptions) =>
      route.get<ConnectorConfigView>(
        `/api/connectors/${segment(connectorId)}/config`,
        callOptions,
      ),
    requestPairing: (connectorId, subject, source, callOptions) =>
      route.post<PairingRequestOutcome>(
        `/api/connectors/${segment(connectorId)}/pairing`,
        {subject, source} satisfies PairingRequestBody,
        callOptions,
      ),
    pendingPairings: callOptions =>
      route.get<PairingRequest[]>('/api/pairing', callOptions),
    settlePairing: (code, decision, callOptions) =>
      route.post<PairingSettleOutcome>(
        `/api/pairing/${segment(code)}`,
        {decision} satisfies AnswerBody,
        callOptions,
      ),
    startChatgptSignIn: callOptions =>
      route.post<ChatgptOutcome>(
        '/api/chatgpt/sign-in',
        undefined,
        callOptions,
      ),
    cancelChatgptSignIn: callOptions =>
      route.post<ChatgptOutcome>(
        '/api/chatgpt/sign-in/cancel',
        undefined,
        callOptions,
      ),
    signOutOfChatgpt: callOptions =>
      route.post<ChatgptOutcome>(
        '/api/chatgpt/sign-out',
        undefined,
        callOptions,
      ),
    events: (listener, eventsOptions) =>
      followEvents(baseUrl, headers, guardedFetch, listener, eventsOptions),
  };

  return client;
}

/** The routes of the world a character lives in, and of her needs, which her world keeps. */
function worldRoutes(
  route: ReturnType<typeof createRoutes>,
): Pick<
  GatewayClient,
  | 'world'
  | 'leaveThing'
  | 'removeThing'
  | 'removePlace'
  | 'letPluginWake'
  | 'previewPlugin'
  | 'addPlugin'
  | 'removePlugin'
  | 'needs'
  | 'switchNeeds'
  | 'setNeedSpeed'
> {
  return {
    world: (characterId, callOptions) =>
      route.get<WorldOutcome>(
        `/api/characters/${segment(characterId)}/world`,
        callOptions,
      ),
    leaveThing: (characterId, thing, callOptions) =>
      route.post<LeaveThingOutcome>(
        `/api/characters/${segment(characterId)}/world/things`,
        thing,
        callOptions,
      ),
    removeThing: (characterId, thingId, callOptions) =>
      route.delete<RemoveThingOutcome>(
        `/api/characters/${segment(characterId)}/world/things/${segment(thingId)}`,
        callOptions,
      ),
    removePlace: (characterId, placeId, callOptions) =>
      route.delete<RemovePlaceOutcome>(
        `/api/characters/${segment(characterId)}/world/places/${segment(placeId)}`,
        callOptions,
      ),
    letPluginWake: (characterId, pluginId, allowed, callOptions) =>
      route.post<PluginWakeOutcome>(
        `/api/characters/${segment(characterId)}/world/plugins/${segment(pluginId)}/wake`,
        {allowed} satisfies PluginWakeBody,
        callOptions,
      ),
    previewPlugin: (characterId, file, callOptions) =>
      route.postFile<PluginPreviewOutcome>(
        `/api/characters/${segment(characterId)}/world/plugin-preview`,
        {body: file, type: scriptFileType},
        callOptions,
      ),
    addPlugin: (characterId, file, callOptions) =>
      route.postFile<PluginAddOutcome>(
        `/api/characters/${segment(characterId)}/world/plugins`,
        {body: file, type: scriptFileType},
        callOptions,
      ),
    removePlugin: (characterId, pluginId, callOptions) =>
      route.delete<PluginRemoveOutcome>(
        `/api/characters/${segment(characterId)}/world/plugins/${segment(pluginId)}`,
        callOptions,
      ),
    needs: (characterId, callOptions) =>
      route.get<NeedsOutcome>(
        `/api/characters/${segment(characterId)}/needs`,
        callOptions,
      ),
    switchNeeds: (characterId, on, callOptions) =>
      route.post<NeedsOutcome>(
        `/api/characters/${segment(characterId)}/needs`,
        {on} satisfies SwitchNeedsBody,
        callOptions,
      ),
    setNeedSpeed: (characterId, needId, speed, callOptions) =>
      route.post<NeedsOutcome>(
        `/api/characters/${segment(characterId)}/needs/${segment(needId)}`,
        {speed} satisfies SetNeedSpeedBody,
        callOptions,
      ),
  };
}

/**
 * The event stream, followed as `GatewayClient`'s `events` says: until
 * the signal aborts, each stream the daemon ends taken up again from the
 * last frame handed on.
 */
async function followEvents(
  baseUrl: string,
  headers: Readonly<Record<string, string>>,
  transport: typeof fetch,
  listener: (event: GatewayEvent) => void,
  eventsOptions: GatewayEventsOptions,
): Promise<void> {
  const {signal, connector} = eventsOptions;
  const aborted = (): boolean => signal.aborted;
  const retryMs = eventsOptions.retryMs ?? defaultRetryMs;
  let reconnected = false;
  // The id of the last frame handed on and applied, sent back on every
  // reconnect: a frame the caller never applied is asked for again, and a
  // `resumed` frame carries no id and moves nothing.
  const cursor = {lastEventId: undefined as string | undefined};

  while (!aborted()) {
    try {
      const response = await transport(
        `${baseUrl}/api/events${query({connector})}`,
        {
          headers:
            cursor.lastEventId === undefined
              ? headers
              : {...headers, 'last-event-id': cursor.lastEventId},
          signal,
        },
      );

      await rejectUnlessOk(response);
      await followStream(
        response,
        {
          listener,
          async onReady(snapshot) {
            const wasReconnect = reconnected;

            reconnected = true;
            await eventsOptions.onReady?.({
              reconnected: wasReconnect,
              snapshot,
            });
          },
          onResumed: () => {
            eventsOptions.onResumed?.();
          },
          cursor,
        },
        signal,
      );
    } catch (error: unknown) {
      if (aborted()) {
        return;
      }

      // The caller's own failure is the caller's, whatever it threw. A
      // daemon that is down or stopping comes back; a refused token or a
      // wrong protocol does not.
      if (error instanceof CallbackFailure) {
        throw error.cause;
      }

      if (
        !(error instanceof GatewayClientError) ||
        (error.status !== 0 && error.status !== 503)
      ) {
        throw error;
      }
    }

    eventsOptions.onLost?.();
    await pause(retryMs, signal);
  }
}

/** A request's body: its text or its bytes, and the media type it travels under. */
type Sent = {
  readonly body: string | Uint8Array<ArrayBuffer>;
  readonly type: string;
};

/**
 * A verb's request, and its answer read: a 200 is the route's outcome as
 * the contract declares it, which the daemon's own types generate, and
 * anything else the envelope of a transport refusal. That is the one trust
 * this client places in the wire, and it lives here alone; the conformance
 * suite holds every daemon's answers to the same declarations.
 */
function createRoutes(
  baseUrl: string,
  headers: Readonly<Record<string, string>>,
  transport: typeof fetch,
): {
  get<Outcome>(path: string, options?: GatewayCallOptions): Promise<Outcome>;
  post<Outcome>(
    path: string,
    body: object | undefined,
    options?: GatewayCallOptions,
  ): Promise<Outcome>;
  /** A file, sent as the file holds it, under its media type. */
  postFile<Outcome>(
    path: string,
    file: Sent,
    options?: GatewayCallOptions,
  ): Promise<Outcome>;
  delete<Outcome>(path: string, options?: GatewayCallOptions): Promise<Outcome>;
} {
  const send = async (
    method: 'GET' | 'POST' | 'DELETE',
    path: string,
    body: Sent | undefined,
    options: GatewayCallOptions | undefined,
  ): Promise<unknown> => {
    const response = await transport(`${baseUrl}${path}`, {
      method,
      headers:
        body === undefined ? headers : {...headers, 'content-type': body.type},
      ...(body === undefined ? {} : {body: body.body}),
      ...(options?.signal === undefined ? {} : {signal: options.signal}),
    });

    await rejectUnlessOk(response);

    return readJson(response, options?.signal);
  };

  /* eslint-disable @typescript-eslint/no-unsafe-type-assertion -- a route answers its outcome under 200, the shape the contract the daemon's types generate gives it */
  return {
    get: async <Outcome>(path: string, options?: GatewayCallOptions) =>
      (await send('GET', path, undefined, options)) as Outcome,
    post: async <Outcome>(
      path: string,
      body: object | undefined,
      options?: GatewayCallOptions,
    ) =>
      (await send(
        'POST',
        path,
        body === undefined
          ? undefined
          : {body: JSON.stringify(body), type: 'application/json'},
        options,
      )) as Outcome,
    postFile: async <Outcome>(
      path: string,
      file: Sent,
      options?: GatewayCallOptions,
    ) => (await send('POST', path, file, options)) as Outcome,
    delete: async <Outcome>(path: string, options?: GatewayCallOptions) =>
      (await send('DELETE', path, undefined, options)) as Outcome,
  };
  /* eslint-enable @typescript-eslint/no-unsafe-type-assertion */
}

/**
 * A value as one segment of a path: the daemon reads it back as given,
 * whatever characters it holds, and never as a path of its own.
 */
function segment(value: string): string {
  return encodeURIComponent(value);
}

/** The query of the parameters given, none when none is. */
function query(
  parameters: Readonly<Record<string, string | undefined>>,
): string {
  const given = Object.entries(parameters).filter(
    (entry): entry is [string, string] => entry[1] !== undefined,
  );

  return given.length === 0 ? '' : `?${new URLSearchParams(given).toString()}`;
}

/**
 * A body cut short or not JSON is a transport failure, never a raw throw —
 * unless the caller cut it short itself, which is its abort and not the
 * daemon's fault.
 */
async function readJson(
  response: Response,
  signal?: AbortSignal,
): Promise<unknown> {
  const text = await response.text().catch((error: unknown) => {
    if (signal?.aborted === true) {
      throw abortedRequest();
    }

    throw new GatewayClientError(
      response.status,
      'malformed_response',
      `The daemon's answer was cut short: ${error instanceof Error ? error.message : String(error)}`,
    );
  });

  try {
    return JSON.parse(text);
  } catch {
    throw new GatewayClientError(
      response.status,
      'malformed_response',
      `The daemon answered ${String(response.status)} with something other than JSON.`,
    );
  }
}

function resolveOptions(options: GatewayClientOptions): {
  baseUrl: string;
  token: string;
} {
  const given = 'baseUrl' in options ? options.baseUrl : options.url;
  // The token rides the fragment to stay out of logs; an error about the
  // URL must not put it there, whatever the fragment holds.
  const shown = given.split('#', 1)[0] ?? given;
  let url: URL;

  try {
    url = new URL(given);
  } catch {
    throw new GatewayClientError(
      0,
      'invalid_url',
      `Not a gateway URL: ${shown}`,
    );
  }

  // The daemon speaks plain HTTP on loopback; anything else is a typo, and
  // a token or a thread must never go anywhere else in the clear.
  if (url.protocol !== 'http:') {
    throw new GatewayClientError(
      0,
      'invalid_url',
      `A gateway URL starts with http://, not ${url.protocol}//: ${shown}`,
    );
  }

  if (!gatewayLoopbackHostnames.has(url.hostname)) {
    throw new GatewayClientError(
      0,
      'invalid_url',
      `A gateway URL points at this machine (127.0.0.1 or localhost), not ${url.hostname}: ${shown}`,
    );
  }

  const token =
    'baseUrl' in options
      ? options.token
      : new URLSearchParams(url.hash.slice(1)).get('token');

  // The token rides a header, so it must be one line of printable ASCII;
  // anything else could not even be sent, and would fail as a raw throw.
  if (token === null || !/^[\x21-\x7E]+$/u.test(token)) {
    throw new GatewayClientError(
      0,
      'invalid_url',
      token === null || token.length === 0
        ? `The gateway URL carries no #token: ${shown}`
        : `The gateway token is not a usable header value: ${shown}`,
    );
  }

  return {baseUrl: url.origin, token};
}

/**
 * What the caller's listener or bootstrap threw, told apart from what the
 * stream did: a bootstrap's own request may fail with the same shape the
 * transport uses, and that is never a reason to reconnect.
 */
class CallbackFailure extends Error {
  constructor(cause: unknown) {
    super('A stream callback failed.', {cause});
  }
}

/** Runs the caller's code; what it throws is its own, never the stream's. */
async function ownFailure<T>(run: () => T | Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error: unknown) {
    throw new CallbackFailure(error);
  }
}

type StreamFollower = {
  readonly listener: (event: GatewayEvent) => void;
  readonly onReady: (snapshot: GatewayReady) => void | Promise<void>;
  readonly onResumed: () => void;
  /** Advanced only once a frame's callback returned: what is applied is what is asked for next. */
  readonly cursor: {lastEventId: string | undefined};
};

/** Reads the stream until the daemon ends it, handing each event on. */
async function followStream(
  response: Response,
  follower: StreamFollower,
  signal: AbortSignal,
): Promise<void> {
  if (response.body === null) {
    return;
  }

  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  const frames = createSseFrameSplitter();

  try {
    for (;;) {
      // A connection the daemon severed is the daemon going away, not a
      // fault of this client's: it is retried like a refused connection.
      const {value, done} = await reader.read().catch((error: unknown) => {
        throw new GatewayClientError(
          0,
          'unreachable',
          `The stream from the daemon broke: ${error instanceof Error ? error.message : String(error)}`,
        );
      });

      if (done) {
        return;
      }

      for (const frame of frames.push(value)) {
        if (frame.data === undefined) {
          continue;
        }

        const data = parseFrameData(frame.data);

        if (frame.event === 'ready') {
          assertProtocol(data);
          await bootstrapOrAbort(
            // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- the daemon is this codebase: past the protocol check, the snapshot is the contract's shape
            () => ownFailure(() => follower.onReady(data as GatewayReady)),
            signal,
          );
        } else if (frame.event === 'resumed') {
          await ownFailure(() => {
            follower.onResumed();
          });
        } else if (isGatewayEvent(data)) {
          await ownFailure(() => {
            follower.listener(data);
          });
        }

        if (frame.id !== undefined) {
          follower.cursor.lastEventId = frame.id;
        }
      }
    }
  } finally {
    // Whatever ended the loop, the socket does not outlive it.
    await reader.cancel().catch(() => undefined);
  }
}

/**
 * Runs the caller's bootstrap, but an abort must not wait out a request
 * of its that hangs: the abort wins the race and a late result is
 * discarded. The abort listener lives only for the wait.
 */
async function bootstrapOrAbort(
  onReady: () => void | Promise<void>,
  signal: AbortSignal,
): Promise<void> {
  let onAbort = (): void => undefined;
  const aborted = new Promise<never>((_resolve, reject) => {
    onAbort = () => {
      reject(new GatewayClientError(0, 'aborted', 'The stream was aborted.'));
    };
  });

  if (signal.aborted) {
    onAbort();
  } else {
    signal.addEventListener('abort', onAbort, {once: true});
  }

  try {
    await Promise.race([
      Promise.resolve(onReady()).catch((error: unknown) => {
        if (!signal.aborted) {
          throw error;
        }
      }),
      aborted,
    ]);
  } finally {
    signal.removeEventListener('abort', onAbort);
    // Nobody may be listening by the time it rejects; that is not a fault.
    aborted.catch(() => undefined);
  }
}

function parseFrameData(data: string): unknown {
  try {
    return JSON.parse(data);
  } catch {
    throw new GatewayClientError(
      200,
      'malformed_event',
      'The daemon sent an event that is not JSON.',
    );
  }
}

function assertProtocol(data: unknown): void {
  const version =
    typeof data === 'object' && data !== null && 'protocolVersion' in data
      ? data.protocolVersion
      : undefined;

  if (version !== gatewayProtocolVersion) {
    throw new GatewayClientError(
      200,
      'protocol_mismatch',
      `The daemon speaks protocol ${String(version)}; this client speaks ${String(gatewayProtocolVersion)}.`,
    );
  }
}

/**
 * The daemon is this codebase, so a frame with a known kind is an event of
 * that kind; one this client does not know is skipped, never a crash.
 */
function isGatewayEvent(data: unknown): data is GatewayEvent {
  return (
    typeof data === 'object' &&
    data !== null &&
    'kind' in data &&
    typeof data.kind === 'string' &&
    Object.hasOwn(eventKinds, data.kind)
  );
}

async function rejectUnlessOk(response: Response): Promise<void> {
  if (response.status === 200) {
    return;
  }

  const text = await response.text().catch(() => '');
  let envelope: unknown;

  try {
    envelope = JSON.parse(text);
  } catch {
    envelope = undefined;
  }

  const error =
    typeof envelope === 'object' && envelope !== null && 'error' in envelope
      ? envelope.error
      : undefined;
  const field = (name: string): string | undefined => {
    const value: unknown =
      typeof error === 'object' && error !== null
        ? Reflect.get(error, name)
        : undefined;

    return typeof value === 'string' ? value : undefined;
  };

  throw new GatewayClientError(
    response.status,
    field('code') ?? 'transport',
    field('message') ?? `The daemon answered ${String(response.status)}.`,
  );
}

function pause(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise(resolve => {
    if (signal.aborted) {
      resolve();

      return;
    }

    const timer = setTimeout(() => {
      signal.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    const onAbort = (): void => {
      clearTimeout(timer);
      resolve();
    };

    signal.addEventListener('abort', onAbort, {once: true});
  });
}

/** The caller's own abort, whenever in the exchange it lands. */
function abortedRequest(): GatewayClientError {
  return new GatewayClientError(0, 'aborted', 'The request was aborted.');
}

/** The platform's fetch says `fetch failed` and keeps the reason in `cause`. */
function describeFetchFailure(error: unknown): string {
  if (!(error instanceof Error)) {
    return String(error);
  }

  return error.cause instanceof Error
    ? `${error.message}: ${error.cause.message}`
    : error.message;
}

/**
 * A fetch, guarded. Every request runs under a signal of its own, derived
 * from the caller's: the platform keeps a listener on a signal it is
 * handed until the request is collected, and a signal reused across
 * reconnects must not gather one per stream. A rejection is named for what
 * it is — the caller's abort, or a daemon that could not be reached, with
 * the fetch's reason.
 */
function createGuardedFetch(transport: typeof fetch): typeof fetch {
  return (input, init) => {
    const {signal, ...rest} = init ?? {};
    const target =
      typeof input === 'string'
        ? input
        : input instanceof URL
          ? input.href
          : input.url;

    if (signal?.aborted === true) {
      return Promise.reject(abortedRequest());
    }

    return transport(input, {
      ...rest,
      ...(signal === undefined || signal === null
        ? {}
        : {signal: AbortSignal.any([signal])}),
    }).catch((error: unknown) => {
      if (signal?.aborted === true) {
        throw abortedRequest();
      }

      throw new GatewayClientError(
        0,
        'unreachable',
        `The daemon at ${target} could not be reached: ${describeFetchFailure(error)}`,
      );
    });
  };
}
