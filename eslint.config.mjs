import js from '@eslint/js';
import tseslint from 'typescript-eslint';

const onlyOneTest = [
  {object: 'describe', property: 'only'},
  {object: 'it', property: 'only'},
  {object: 'test', property: 'only'},
];

const canonicalHome = {
  importNames: ['tmpdir'],
  message:
    'A test makes its home with tests/conformance/harness/home.ts, whose temp root is canonical: macOS links its temp folder elsewhere.',
};

const observedWaits =
  'A test waits only on what it can observe: a printed line, a frame, a request reaching a stand-in server, an exit, a file. Never a sleep.';

const pureRules =
  "One of the page's pure rules, tested in Node: what the browser, a timer or the clock says comes in as an input.";

export default tseslint.config(
  // Generated from the Rust wire types; neither written nor styled by hand.
  {ignores: ['packages/wire/src/contract/generated/']},
  js.configs.recommended,
  ...tseslint.configs.strictTypeChecked,
  {
    files: ['packages/**/*.ts', 'packages/**/*.tsx', 'tests/**/*.ts'],
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      '@typescript-eslint/consistent-type-imports': [
        'error',
        {prefer: 'type-imports', fixStyle: 'inline-type-imports'},
      ],
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/no-non-null-assertion': 'error',
      // Google TS style (gts) core rules not covered by the presets above.
      'block-scoped-var': 'error',
      eqeqeq: 'error',
      // Playwright fixtures take their dependencies as a destructured
      // parameter; one that needs none is spelled `{}`.
      'no-empty-pattern': ['error', {allowObjectPatternsAsParameters: true}],
      'no-var': 'error',
      'prefer-arrow-callback': 'error',
      'prefer-const': 'error',
    },
  },
  {
    files: ['packages/**/*.test.ts', 'tests/**/*.ts'],
    rules: {
      'no-restricted-properties': ['error', ...onlyOneTest],
    },
  },
  {
    files: ['tests/**/*.ts'],
    ignores: ['tests/conformance/harness/home.ts'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          paths: [
            {name: 'node:os', ...canonicalHome},
            {name: 'os', ...canonicalHome},
          ],
        },
      ],
    },
  },
  // The suites' own tests, not their harness.
  {
    files: ['tests/conformance/*.test.ts', 'tests/browser/*.spec.ts'],
    rules: {
      'no-restricted-syntax': [
        'error',
        {
          selector:
            'CallExpression[callee.name=/^(it|test)$/] > Literal:first-child:not([value=/^[a-z0-9-]+(\\.[a-z0-9-]+)+: \\S/])',
          message:
            "A test's title is its id, an area and a name joined by a dot, then a colon, a space and the behavior as a sentence: `lifecycle.address-line: serve prints its address ...`.",
        },
        {
          selector:
            'CallExpression[callee.name=/^(it|test)$/] > TemplateLiteral:first-child',
          message: "A test's title is a plain string, its id first.",
        },
      ],
      'no-restricted-globals': [
        'error',
        {name: 'setTimeout', message: observedWaits},
        {name: 'setInterval', message: observedWaits},
      ],
      'no-restricted-imports': [
        'error',
        {
          paths: [
            {name: 'node:os', ...canonicalHome},
            {name: 'os', ...canonicalHome},
            {name: 'node:timers/promises', message: observedWaits},
            {name: 'timers/promises', message: observedWaits},
            {name: 'node:timers', message: observedWaits},
            {name: 'timers', message: observedWaits},
          ],
        },
      ],
      'no-restricted-properties': [
        'error',
        ...onlyOneTest,
        {property: 'waitForTimeout', message: observedWaits},
      ],
    },
  },
  {
    files: ['packages/*/src/**/*.ts', 'packages/*/src/**/*.tsx'],
    ignores: ['**/*.test.ts'],
    rules: {
      '@typescript-eslint/no-unsafe-type-assertion': 'error',
      complexity: ['error', 20],
      'max-lines': [
        'error',
        {max: 1000, skipBlankLines: true, skipComments: true},
      ],
      'max-lines-per-function': [
        'error',
        {max: 200, skipBlankLines: true, skipComments: true},
      ],
    },
  },
  // Everything a page shows is one value, and every change to it a pure
  // function of that value and one input; only its sessions and its
  // components meet the browser.
  {
    files: ['packages/page/src/*.ts'],
    ignores: [
      'packages/page/src/*.test.ts',
      'packages/page/src/*session.ts',
      'packages/page/src/surface.ts',
      'packages/page/src/thread-scroll.ts',
      'packages/page/src/window-link.ts',
    ],
    rules: {
      'no-restricted-globals': [
        'error',
        ...[
          'window',
          'document',
          'navigator',
          'location',
          'history',
          'localStorage',
          'sessionStorage',
          'fetch',
          'EventSource',
          'BroadcastChannel',
          'setTimeout',
          'setInterval',
          'clearTimeout',
          'clearInterval',
          'requestAnimationFrame',
          'cancelAnimationFrame',
          'queueMicrotask',
          'performance',
        ].map(name => ({name, message: pureRules})),
      ],
      'no-restricted-properties': [
        'error',
        {object: 'Date', property: 'now', message: pureRules},
      ],
      'no-restricted-syntax': [
        'error',
        {
          selector: "NewExpression[callee.name='Date'][arguments.length=0]",
          message: pureRules,
        },
      ],
    },
  },
);
