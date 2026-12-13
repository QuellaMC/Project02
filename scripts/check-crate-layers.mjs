// What a client of the daemon is made of reaches nothing of the daemon:
// the Telegram connector reads the daemon in the wire's own types, as the
// page does, and the wire, the domain and the primitives beneath them
// depend on nothing above them. The box a script runs in knows nothing of
// the hosts that run their scripts in it.
import {execFileSync} from 'node:child_process';

/** Each crate named here may depend on these crates of the workspace alone. */
const layers = {
  'p02-shared': [],
  'p02-core': ['p02-shared'],
  'p02-wire': ['p02-core', 'p02-shared'],
  'p02-telegram': ['p02-wire', 'p02-core', 'p02-shared'],
  'p02-box': ['p02-core', 'p02-shared'],
};

const metadata = JSON.parse(
  execFileSync(
    'cargo',
    ['metadata', '--no-deps', '--format-version', '1', '--offline'],
    {encoding: 'utf8', maxBuffer: 64 * 1024 * 1024},
  ),
);
const workspace = new Set(metadata.packages.map(crate => crate.name));
const violations = [];

for (const crate of metadata.packages) {
  const allowed = layers[crate.name];

  if (allowed === undefined) {
    continue;
  }

  for (const dependency of crate.dependencies) {
    if (
      dependency.kind !== 'dev' &&
      workspace.has(dependency.name) &&
      !allowed.includes(dependency.name)
    ) {
      violations.push(
        `${crate.name} depends on ${dependency.name}, and may depend on ${allowed.length === 0 ? 'no crate of the workspace' : allowed.join(', ')} alone.`,
      );
    }
  }
}

if (violations.length > 0) {
  for (const violation of violations) {
    console.error(violation);
  }
  process.exit(1);
}

console.log(
  `crate-layers: ${Object.keys(layers).join(', ')} depend on the crates beneath them alone.`,
);
