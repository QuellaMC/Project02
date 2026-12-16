# AGENTS.md

A personal app in early development. The people who use it are not
engineers: they install it, pick a character, and talk to her.

The model proposes. The runtime decides and commits: raw model output never
changes stored state, and an action on the person's files, accounts,
messages, money or settings goes through the runtime's checks and, when
needed, the person's confirmation.

The character is a person, not a bot under policy. The framework gives her
mechanics — a heartbeat, tools, memory — and never rules on her behavior.
What she does comes from her persona and from what the person tells her,
and what the app tells her is said to her, as to a person, about her own
situation.

**Simplicity is the ultimate sophistication.** Complexity that remains is
thinking that stopped early. Every line of code and documentation should
read as if it had been written correctly the first time.

## How Strict to Be

Strict in three places, and only these:

1. **The person's data survives** a crash, an interrupted write or a second
   window: append-only logs, whole-file atomic writes, one writer per file.
2. **Secrets stay secret.** Keys are never logged, recorded or shown back.
3. **Only the person decides.** Only paired people reach her, and nothing
   acts on the person's machine, accounts, messages or money without their
   say.

Everywhere else, the simplest thing that works:

- Read stored data forgivingly. Skip or repair what cannot be used, and say
  so, rather than refusing the whole home. Add a field with a default
  rather than a version bump that locks older data out.
- Validate where outside data comes in: the wire, files, model output.
  Inside, trust our own types, and test the code rather than guard it
  against itself.
- Build for what a person can actually do. A case that takes deliberate
  effort to produce gets no handling, tests or docs.
- When something a person would notice fails, tell them plainly what broke
  and what to do next.

## Writing Code

- **No patching.** Fix a break at its cause: no special cases or flags
  routed around a problem. Rewriting is in scope.
- **One job, one place.** A rule lives in one place, and every change of a
  kind goes through one path; two paths doing one job are merged. The
  daemon keeps the hard parts, once: a client renders what it says and
  works nothing out.
- **Code explains itself.** Names carry the _what_. A comment says only
  what no reader could learn from the code: why it is this way and not the
  obvious other, or an outside rule it obeys, in a sentence or two beside
  its line. Never restate a name, type, signature or test title, narrate
  steps, list a module's contents or tell its history, and write no
  `# Errors` or `# Panics` sections. A change that makes a comment untrue
  fixes or deletes it. An `#[expect]` reason says why in a few words, never
  the text of the line below. No commented-out code, no type-level
  cleverness.
- **No residue.** When something goes, its tests, fixtures and docs go with
  it.
- **Reuse before building:** this repository, then the standard library and
  existing dependencies, then a maintained package. Name every new runtime
  dependency, and the alternative you rejected, in the PR.
- **Grow from working behavior.** No speculative frameworks, placeholder
  APIs or fields for a someday caller.
- **Settings are a last resort.** Add one only for a real person who would
  change it; otherwise pick a good default.
- Prefer deterministic code wherever model judgment is not needed. This
  project has not shipped: keep a shape only when a person's data or
  scripts depend on it.

## Testing

Test what a person or a calling module would notice if it broke. One
behavior, one test: do not prove again in a unit test what an end-to-end
test proves, nor write a case per branch of one behavior. What a person or
a client sees is proved against the binary in `tests/conformance`, the page
in `tests/browser`, and logic worth pinning alone, or what no client can
bring about, in Rust tests under `crates/`.

Tests never reach a live model provider or external service: they use
fakes or the harness's stand-in servers. Before asserting that something
did not happen, wait for something that must happen after it. Coverage
thresholds are a floor, not a target: when removing a test drops a package
below one, lower it in the same PR and say why.

## Working

- The code and tests are the source of truth for what exists. When the
  request, the code and this file disagree, say so rather than resolving it
  silently.
- A crate's or package's `README.md`, where it has one, says what its code
  cannot: read it before changing that code.
- Do what was asked. Do not grow a feature because a larger one feels
  convenient; park good ideas in the PR description.
- Run the gates CI runs, then say what changed, how it was tested, and what
  is still open. Plans are short: what changes for the person, the
  decisions, the steps.
- Reviews are suggestions. Adopt what fixes a problem a person could hit,
  decline the rest in a sentence, and stop after two rounds unless a real
  bug is still open.
- One part, one branch, one PR, merged before the next starts unless the
  owner stacks them; every change reaches `main` through a PR. Keep each
  commit coherent: the PR description is the record of a change.
- Sign commits (`git commit -S`), and put no agent or platform branding in
  commits, PRs, code or generated files. The pull-request check refuses
  both, and by then the commits have to be rewritten.
- Document only what is useful, stable and not discoverable from the code.
