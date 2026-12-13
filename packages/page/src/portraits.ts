/**
 * Each character's portrait as a surface of the page keeps it, the chat and
 * each window of hers alike: asked for once health says she has one, kept
 * for as long as the text health gives it stays the same, asked for again
 * when that text changes, and let go when she has none or is gone. A
 * picture that cannot be had, whatever the reason, is none: her face keeps
 * her initial, and nothing is said. A picture is made once, as an `<img>`
 * draws it, and every face of hers shares it. The surface's client is
 * handed in, so these rules are tested in Node.
 */
import type {
  GatewayHealth,
  Portrait,
  PortraitOutcome,
} from '@project02/wire/contract';
import type {GatewayClient} from '@project02/wire/client';

/** Her portrait as a surface keeps it: the text health gave it, and her picture once it is read. */
type Kept = {
  readonly portrait: string;
  /** Her picture as an `<img>` draws it; none until it is read, and none when it cannot be had. */
  readonly picture?: string;
};

/** What a surface keeps of the portraits health names: each character's, by her id. */
export type Portraits = {readonly portraits: ReadonlyMap<string, Kept>};

export const noPortraits: Portraits = {portraits: new Map()};

/** What keeping portraits needs of a surface: its value, the one way it changes, and its client. */
type Keeping<State extends Portraits> = {
  readonly getState: () => State;
  readonly apply: (reduce: (state: State) => State) => void;
  readonly client: Pick<GatewayClient, 'portrait'>;
};

/** A picture as an `<img>` draws it: its bytes as they came, in a data URL. */
export function pictureOf({mediaType, data}: Portrait): string {
  return `data:${mediaType};base64,${data}`;
}

/** How a face finds her picture among those `kept` holds: none while it holds none of hers. */
export function picturesIn(
  kept: Portraits,
): (characterId: string) => string | undefined {
  return characterId => kept.portraits.get(characterId)?.picture;
}

/**
 * The surface's keeper of portraits, given health each time the surface
 * hears it: what it keeps changes as `portraitsSaid` says, and each
 * portrait new there is asked for, once. Nothing else asks.
 */
export function keepPortraits<State extends Portraits>({
  getState,
  apply,
  client,
}: Keeping<State>): (health: GatewayHealth) => void {
  return health => {
    const before = getState().portraits;

    apply(state => portraitsSaid(state, health));

    for (const [characterId, kept] of getState().portraits) {
      if (before.get(characterId) !== kept) {
        // One nothing answered is no picture, as one that is not a picture is.
        void client.portrait(characterId).then(
          outcome => {
            apply(state =>
              portraitRead(state, characterId, kept.portrait, outcome),
            );
          },
          () => undefined,
        );
      }
    }
  };
}

/**
 * Health as a surface hears it: a character it says has a portrait keeps
 * what the surface holds of hers while its text is the same, and is kept
 * anew, with no picture, when it is not; anyone else is let go.
 */
function portraitsSaid<State extends Portraits>(
  state: State,
  health: GatewayHealth,
): State {
  const portraits = new Map<string, Kept>();

  for (const {id, portrait} of health.characters) {
    const kept = state.portraits.get(id);

    if (portrait !== undefined) {
      portraits.set(id, kept?.portrait === portrait ? kept : {portrait});
    }
  }

  return portraits.size === state.portraits.size &&
    [...portraits].every(([id, kept]) => state.portraits.get(id) === kept)
    ? state
    : {...state, portraits};
}

/**
 * What the daemon answered when her portrait was asked for under the text
 * `portrait`: her picture, while that is still the text kept of hers; any
 * other answer leaves her without one.
 */
function portraitRead<State extends Portraits>(
  state: State,
  characterId: string,
  portrait: string,
  outcome: PortraitOutcome,
): State {
  return state.portraits.get(characterId)?.portrait !== portrait ||
    outcome.status !== 'ok'
    ? state
    : {
        ...state,
        portraits: new Map(state.portraits).set(characterId, {
          portrait,
          picture: pictureOf(outcome),
        }),
      };
}
