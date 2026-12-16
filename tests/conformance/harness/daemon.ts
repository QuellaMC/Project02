import {spawn, type ChildProcess} from 'node:child_process';
import {setTimeout as sleep} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';

import {onTestFinished} from './runner.ts';
import {attachEvidence, ceilingMs, waitFailure, within} from './wait.ts';

type Command = readonly string[];

const repositoryRoot = fileURLToPath(new URL('../../..', import.meta.url));

const serveCommand = commandOf(
  'PROJECT02_SERVE_CMD',
  'target/debug/project02 serve',
);
const inspectCommand = commandOf(
  'PROJECT02_INSPECT_CMD',
  'target/debug/project02 inspect',
);
const connectorCommand = commandOf(
  'PROJECT02_CONNECTOR_CMD',
  'target/debug/project02 telegram',
);
const terminalCommand = [
  'python3',
  fileURLToPath(new URL('terminal.py', import.meta.url)),
];
const addressPrefix = 'PROJECT02_GATEWAY=';

export type Address = {
  readonly url: string;
  readonly origin: string;
  readonly token: string;
};

export type Run = {
  readonly pid: number;
  readonly stdout: () => string;
  readonly stderr: () => string;
  readonly printed: (line: string) => Promise<void>;
  readonly printedOnStderr: (line: string) => Promise<void>;
  readonly signal: (name: NodeJS.Signals) => void;
  readonly exit: () => Promise<number | null>;
  readonly stop: () => Promise<number | null>;
};

export type Serve = Run & {
  readonly address: () => Promise<Address>;
};

export type Daemon = Serve & Address;

export type Terminal = Serve & {
  readonly shows: (text: string) => Promise<void>;
  readonly type: (text: string) => void;
  readonly hangUp: () => void;
};

const inherited = Object.fromEntries(
  Object.entries(process.env).filter(
    ([name]) => !name.startsWith('PROJECT02_TEST_'),
  ),
);

/**
 * Mid-afternoon now, so what rings at a time of her day, her sleep times
 * among them, is hours from any run.
 */
export const afternoon = ((): string => {
  const ahead = ((15 - new Date().getUTCHours() + 36) % 24) - 12;

  return ahead === 0
    ? 'UTC'
    : `Etc/GMT${ahead > 0 ? '-' : '+'}${String(Math.abs(ahead))}`;
})();

export function serve(
  args: readonly string[],
  env: Readonly<Record<string, string>> = {},
): Serve {
  return withAddress(start('serve', [...serveCommand, ...args], env));
}

export function terminal(
  args: readonly string[],
  env: Readonly<Record<string, string>> = {},
): Terminal {
  const started = start(
    'serve',
    [...terminalCommand, ...serveCommand, ...args],
    env,
    'pipe',
  );

  return {
    ...withAddress(started),
    shows: async text => {
      await started.awaiting(
        `serve to show "${text}"`,
        started.run.stdout,
        shown => (shown.includes(text) ? text : undefined),
      );
    },
    type: text => {
      started.child.stdin?.write(text);
    },
    hangUp: () => {
      started.child.stdin?.end();
    },
  };
}

function withAddress({run, awaiting}: Started): Serve {
  return {
    ...run,
    address: async () =>
      addressOf(
        await awaiting(
          'serve to print its address',
          run.stdout,
          lineMatching(printed => printed.startsWith(addressPrefix)),
        ),
      ),
  };
}

function lineMatching(
  match: (line: string) => boolean,
): (output: string) => string | undefined {
  return output => output.split('\n').slice(0, -1).find(match);
}

type Started = {
  readonly run: Run;
  readonly child: ChildProcess;
  readonly awaiting: (
    what: string,
    output: () => string,
    found: (output: string) => string | undefined,
  ) => Promise<string>;
};

export function inspect(
  args: readonly string[],
  env: Readonly<Record<string, string>> = {},
): Run {
  return start('inspect', [...inspectCommand, ...args], env).run;
}

export function connector(
  args: readonly string[],
  env: Readonly<Record<string, string>> = {},
): Run {
  return start('the connector', [...connectorCommand, ...args], env).run;
}

export async function startDaemon(
  home: string,
  env: Readonly<Record<string, string>> = {},
): Promise<Daemon> {
  const run = serve(['--store', home, '--init'], env);

  return {...run, ...(await run.address())};
}

export const fixedReplies = {PROJECT02_TEST_PROVIDER: 'deterministic'};

/**
 * In a process group of its own, so a signal reaches whatever it started.
 * A terminal's lines end in CRLF, read as LF.
 */
function start(
  name: string,
  commandLine: readonly string[],
  env: Readonly<Record<string, string>>,
  stdin: 'ignore' | 'pipe' = 'ignore',
): Started {
  const [command = '', ...commandArgs] = commandLine;
  const child = spawn(command, commandArgs, {
    cwd: repositoryRoot,
    env: {...inherited, TZ: afternoon, ...env},
    detached: true,
    stdio: [stdin, 'pipe', 'pipe'],
  });
  const {pid, stdout: out, stderr: err} = child;

  // A command that cannot start has no pid, below; its error event only
  // repeats that.
  child.once('error', () => undefined);

  if (pid === undefined || out === null || err === null) {
    throw new Error(`Could not start ${commandLine.join(' ')}.`);
  }

  let stdout = '';
  let stderr = '';
  let exitCode: number | null | undefined;
  const shown = (): string => stdout.replaceAll('\r\n', '\n');
  const checks = new Set<() => void>();
  const changed = (): void => {
    for (const check of [...checks]) {
      check();
    }
  };
  // `close`, not `exit`: only then has everything it printed been read.
  const closed = new Promise<number | null>(resolve => {
    child.once('close', code => {
      exitCode = code;
      resolve(code);
      changed();
    });
  });

  out.setEncoding('utf8').on('data', (chunk: string) => {
    stdout += chunk;
    changed();
  });
  err.setEncoding('utf8').on('data', (chunk: string) => {
    stderr += chunk;
    changed();
  });
  attachEvidence(
    () =>
      `${commandLine.join(' ')} (pid ${String(pid)}${
        exitCode === undefined ? '' : `, exited ${String(exitCode)}`
      })\nstdout:\n${stdout}\nstderr:\n${stderr}`,
  );
  onTestFinished(async () => {
    signalGroup(pid, 'SIGKILL');
    await within(`pid ${String(pid)} to go after SIGKILL`, closed);
    await groupGone(pid);
  });

  const signal = (signalName: NodeJS.Signals): void => {
    process.kill(-pid, signalName);
  };
  const exit = (): Promise<number | null> => within(`${name} to exit`, closed);

  /** An idle deadline: a daemon starting under load is slow, not silent. */
  const awaiting: Started['awaiting'] = (what, output, find) => {
    const failed = waitFailure(what);

    return new Promise<string>((resolve, reject) => {
      let timer: NodeJS.Timeout | undefined;
      const check = (): void => {
        const found = find(output());

        clearTimeout(timer);

        if (found !== undefined) {
          checks.delete(check);
          resolve(found);
        } else if (exitCode !== undefined) {
          checks.delete(check);
          reject(failed.because(`${name} exited first`));
        } else {
          timer = setTimeout(() => {
            checks.delete(check);
            reject(failed.ceiling());
          }, ceilingMs);
        }
      };

      checks.add(check);
      check();
    });
  };

  return {
    run: {
      pid,
      stdout: shown,
      stderr: () => stderr,
      printed: async text => {
        await awaiting(
          `${name} to print "${text}"`,
          shown,
          lineMatching(printed => printed === text),
        );
      },
      printedOnStderr: async text => {
        await awaiting(
          `${name} to print "${text}" on stderr`,
          () => stderr,
          lineMatching(printed => printed === text),
        );
      },
      signal,
      exit,
      stop: () => {
        signal('SIGINT');

        return exit();
      },
    },
    child,
    awaiting,
  };
}

function commandOf(variable: string, fallback: string): Command {
  return (process.env[variable] ?? fallback).trim().split(/\s+/u);
}

function addressOf(line: string): Address {
  const url = line.slice(addressPrefix.length);

  return {
    url,
    origin: new URL(url).origin,
    // From the line itself: a parsed fragment comes back percent-encoded.
    token: /#token=(.*)$/u.exec(url)?.[1] ?? '',
  };
}

async function groupGone(pid: number): Promise<void> {
  const failed = waitFailure(
    `the group of pid ${String(pid)} to go after SIGKILL`,
  );
  const deadline = Date.now() + ceilingMs;

  while (Date.now() < deadline) {
    try {
      process.kill(-pid, 0);
    } catch {
      return;
    }

    await sleep(20);
  }

  throw failed.ceiling();
}

function signalGroup(pid: number, name: NodeJS.Signals): void {
  try {
    process.kill(-pid, name);
  } catch (error: unknown) {
    if (!(
      error instanceof Error &&
      'code' in error &&
      error.code === 'ESRCH'
    )) {
      throw error;
    }
  }
}
