# project02-shell

The app a person installs, on Tauri 2. It builds only where a webview's
development files are: on Linux, `pkg-config`, `libwebkit2gtk-4.1-dev`,
`libayatana-appindicator3-dev`, `librsvg2-dev` and `libxdo-dev`; on
Windows, the MSVC build tools and WebView2; on macOS, Xcode's command line
tools.

This system's bundles are made from the repository root with
`pnpm install`, `pnpm build:web`, which builds the page the daemon embeds,
and `pnpm exec tauri build`; they land in `target/release/bundle`.

`THIRD-PARTY-NOTICES.txt` is made with the network at hand: offline,
cargo-about puts the canonical texts in place of those some crates keep
only in their repository, and `pnpm check:rust` reports the difference.
