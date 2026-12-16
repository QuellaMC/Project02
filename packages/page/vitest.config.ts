import {defineConfig} from 'vitest/config';

export default defineConfig({
  test: {
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,tsx}'],
      // The page's sessions and its components need a browser to run whole;
      // the browser suite is their cover. Everything else the page owns —
      // its stores, every rule a surface follows — is covered here. The
      // fixtures are the tests' own.
      exclude: [
        'src/fixtures.ts',
        'src/surface.ts',
        'src/session.ts',
        'src/settings-session.ts',
        'src/phone-session.ts',
        'src/world-session.ts',
        'src/window-link.ts',
        'src/thread-scroll.ts',
        'src/phone-*.tsx',
        'src/world-*.tsx',
        'src/window-bar.tsx',
        'src/main.tsx',
        'src/app.tsx',
        'src/thread.tsx',
        'src/dock-view.tsx',
        'src/welcome.tsx',
        'src/settings-*.tsx',
        'src/chat-*.tsx',
        'src/faces.tsx',
      ],
      reporter: ['text', 'json-summary'],
      thresholds: {
        statements: 97.5,
        branches: 93.2,
        functions: 98.9,
        lines: 97.4,
      },
    },
  },
});
