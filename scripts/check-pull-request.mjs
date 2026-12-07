// What a pull request carries beside its code: a branch named for its kind,
// a description with its summary and its tests, signed commits, and no
// agent's or platform's branding in the description, the commit messages or
// the files. CI hands it the branch, the description and the commits'
// range as PR_BRANCH, PR_BODY, PR_BASE and PR_HEAD.
import {execFileSync} from 'node:child_process';
import {existsSync, readFileSync} from 'node:fs';

const branchName = /^(feature|fix|docs|chore)\/[a-z0-9]+(-[a-z0-9]+)*$/;
const branding = [
  /^co-authored-by:.*\b(anthropic|claude|codex|openai|chatgpt|copilot|cursor|gemini|devin)\b/im,
  /generated (with|by)\W+(\w+\W+){0,3}(claude|codex|chatgpt|copilot|cursor|gemini|devin)\b/i,
  /\u{1F916}/u,
];
const textFile =
  /\.(?:ts|tsx|mts|cts|mjs|cjs|js|json|md|html|css|yml|yaml|rs|toml|txt|hbs|py|sh)$/;

const {PR_BRANCH = '', PR_BODY = '', PR_BASE = '', PR_HEAD = ''} = process.env;
const problems = [];

function git(...args) {
  return execFileSync('git', args, {encoding: 'utf8', maxBuffer: 1 << 28});
}

function brands(text) {
  return branding.some(pattern => pattern.test(text));
}

if (!branchName.test(PR_BRANCH)) {
  problems.push(
    `The branch "${PR_BRANCH}" is not feature/, fix/, docs/ or chore/ and a short name of lowercase words joined by hyphens.`,
  );
}

for (const heading of ['Summary', 'Tests']) {
  const section = new RegExp(
    `^## ${heading}[ \\t]*$([\\s\\S]*?)(?=^## |(?![\\s\\S]))`,
    'm',
  ).exec(PR_BODY);

  if (section === null || section[1].trim() === '') {
    problems.push(
      `The description has no "## ${heading}" section, or it is empty.`,
    );
  }
}

if (brands(PR_BODY)) {
  problems.push("The description carries an agent's or a platform's branding.");
}

for (const commit of git('rev-list', `${PR_BASE}..${PR_HEAD}`).split('\n')) {
  if (commit === '') {
    continue;
  }

  const object = git('cat-file', 'commit', commit);
  const subject = git('log', '-1', '--format=%h %s', commit).trim();

  if (!/^gpgsig /m.test(object.split('\n\n')[0])) {
    problems.push(`The commit ${subject} is not signed.`);
  }

  if (brands(git('log', '-1', '--format=%B', commit))) {
    problems.push(
      `The commit ${subject} carries an agent's or a platform's branding.`,
    );
  }
}

for (const path of git('ls-files', '-z').split('\0')) {
  if (
    textFile.test(path) &&
    path !== 'scripts/check-pull-request.mjs' &&
    existsSync(path) &&
    brands(readFileSync(path, 'utf8'))
  ) {
    problems.push(`${path} carries an agent's or a platform's branding.`);
  }
}

if (problems.length > 0) {
  for (const problem of problems) {
    console.error(problem);
  }
  process.exit(1);
}

console.log(
  'pull-request: the branch, the description, the commits and the files are as this repository keeps them.',
);
