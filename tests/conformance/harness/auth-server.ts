import type {IncomingMessage, ServerResponse} from 'node:http';
import {text} from 'node:stream/consumers';

import {served} from './server.ts';
import {attachEvidence} from './wait.ts';

export type AuthRequest = {
  readonly path: string;
  readonly fields: Readonly<Record<string, unknown>>;
};

export type Account = {
  readonly email: string;
  readonly chatgpt?: {readonly accountId: string; readonly plan: string};
};

export type IssuedCode = {
  readonly userCode: string;
  readonly expiresAt: number;
};

export type AuthServer = {
  readonly env: {readonly PROJECT02_TEST_OPENAI_AUTH: string};
  readonly page: string;
  readonly callback: string;
  readonly requests: readonly AuthRequest[];
  readonly code: () => IssuedCode | undefined;
  readonly approve: (account?: Account) => void;
  readonly accessToken: () => string | undefined;
  readonly secrets: () => readonly string[];
};

/** Codex's public OAuth client. */
export const codexClient = 'app_EMoamEEZ73f0CkXaXp7hrann';

export const sam = {
  email: 'sam@example.com',
  chatgpt: {accountId: 'acct-sam', plan: 'Plus'},
} as const satisfies Account;

function jwt(payload: object): string {
  const encode = (value: object) =>
    Buffer.from(JSON.stringify(value)).toString('base64url');

  return `${encode({alg: 'none'})}.${encode(payload)}.signature`;
}

/** Years on, whatever the clock says. */
const accessExpiry = 2_000_000_000;

export async function startAuthServer(
  codeLifetimeMs = 15 * 60 * 1000,
): Promise<AuthServer> {
  const requests: AuthRequest[] = [];
  const secrets: string[] = [];
  const codes: (IssuedCode & {readonly deviceAuthId: string})[] = [];
  let approved:
    {readonly deviceAuthId: string; readonly account: Account} | undefined;
  let grant:
    | {
        readonly code: string;
        readonly verifier: string;
        readonly account: Account;
      }
    | undefined;
  let refreshToken:
    {readonly token: string; readonly account: Account} | undefined;
  let accessToken: string | undefined;
  let issued = 0;
  const secret = (kind: string): string => {
    issued += 1;

    const made = `${kind}-${String(issued)}-secret`;

    secrets.push(made);

    return made;
  };
  const tokens = (account: Account, withIdToken: boolean): object => {
    accessToken = jwt({exp: accessExpiry, jti: secret('access')});

    const idToken = jwt({
      email: account.email,
      jti: secret('id'),
      ...(account.chatgpt === undefined
        ? {}
        : {
            'https://api.openai.com/auth': {
              chatgpt_account_id: account.chatgpt.accountId,
              chatgpt_plan_type: account.chatgpt.plan,
            },
          }),
    });

    refreshToken = {token: secret('refresh'), account};
    secrets.push(accessToken, idToken);

    return {
      access_token: accessToken,
      refresh_token: refreshToken.token,
      ...(withIdToken ? {id_token: idToken} : {}),
      expires_in: 864_000,
    };
  };
  const answer = (path: string, fields: Readonly<Record<string, unknown>>) => {
    switch (path) {
      case '/api/accounts/deviceauth/usercode': {
        const code = {
          deviceAuthId: secret('device'),
          userCode: `CODE-${String(codes.length + 1)}`,
          expiresAt: Date.now() + codeLifetimeMs,
        };

        codes.push(code);

        return {
          status: 200,
          body: {
            device_auth_id: code.deviceAuthId,
            user_code: code.userCode,
            interval: '0.05',
            expires_at: new Date(code.expiresAt).toISOString(),
          },
        };
      }
      case '/api/accounts/deviceauth/token': {
        // OpenAI answers 403 until the person approves the code.
        if (
          approved === undefined ||
          fields['device_auth_id'] !== approved.deviceAuthId
        ) {
          return {status: 403, body: {}};
        }

        grant = {
          code: secret('authorization'),
          verifier: secret('verifier'),
          account: approved.account,
        };
        approved = undefined;

        return {
          status: 200,
          body: {authorization_code: grant.code, code_verifier: grant.verifier},
        };
      }
      case '/oauth/token':
        if (
          fields['grant_type'] === 'authorization_code' &&
          grant !== undefined &&
          fields['code'] === grant.code
        ) {
          const {account} = grant;

          grant = undefined;

          return {status: 200, body: tokens(account, true)};
        }

        if (
          fields['grant_type'] === 'refresh_token' &&
          refreshToken !== undefined &&
          fields['refresh_token'] === refreshToken.token
        ) {
          return {status: 200, body: tokens(refreshToken.account, false)};
        }

        return {status: 401, body: {error: {message: 'refresh_token_reused'}}};
      default:
        return {status: 404, body: {}};
    }
  };
  const respond = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const body = await text(request);
    // The daemon sends a form or a JSON object, nothing else.
    const fields =
      request.headers['content-type'] === 'application/x-www-form-urlencoded'
        ? Object.fromEntries(new URLSearchParams(body))
        : (JSON.parse(body) as Readonly<Record<string, unknown>>);
    const path = request.url ?? '';

    requests.push({path, fields});

    const {status, body: answered} = answer(path, fields);

    response
      .writeHead(status, {'content-type': 'application/json'})
      .end(JSON.stringify(answered));
  };
  const {port} = await served(respond);
  const base = `http://127.0.0.1:${String(port)}`;

  attachEvidence(
    () =>
      `OpenAI's sign-in: ${requests.map(request => request.path).join(', ')}`,
  );

  return {
    env: {PROJECT02_TEST_OPENAI_AUTH: base},
    page: `${base}/codex/device`,
    callback: `${base}/deviceauth/callback`,
    requests,
    code: () => {
      const newest = codes.at(-1);

      return newest === undefined
        ? undefined
        : {userCode: newest.userCode, expiresAt: newest.expiresAt};
    },
    approve: (account = sam) => {
      const newest = codes.at(-1);

      if (newest !== undefined) {
        approved = {deviceAuthId: newest.deviceAuthId, account};
      }
    },
    accessToken: () => accessToken,
    secrets: () => secrets,
  };
}
