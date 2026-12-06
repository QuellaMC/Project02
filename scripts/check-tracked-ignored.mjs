// A file stays tracked once committed, whatever .gitignore says later, and
// each change to it is committed unseen: dependency folders, caches, build
// output and local notes stay out of the index only while nothing in it
// matches .gitignore.
import {execFileSync} from 'node:child_process';

const tracked = execFileSync(
  'git',
  ['ls-files', '-z', '--cached', '--ignored', '--exclude-standard'],
  {encoding: 'utf8'},
)
  .split('\0')
  .filter(path => path !== '');

if (tracked.length > 0) {
  console.error('These tracked files match .gitignore:');
  for (const path of tracked) {
    console.error(`  ${path}`);
  }
  console.error(
    'Untrack each with `git rm --cached <path>`, or stop ignoring it in .gitignore.',
  );
  process.exit(1);
}

console.log('tracked-ignored: no tracked file matches .gitignore.');
