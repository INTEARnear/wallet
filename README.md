# Intear Wallet

An open source wallet that can be accessed at [wallet.intear.tech](https://wallet.intear.tech).


## Features Overview

Check out [Features Overview](https://intea.rs/wallet) on our website.


## Running Locally

You need both the Rust toolchain and Node installed.

1. Install Rust targets + cargo-leptos + patch-crate if you haven't already:

```bash
cargo install cargo-leptos
cargo install patch-crate
rustup target add wasm32-unknown-unknown
```

2. Install JS dependencies:

```bash
npm install -D
```

3. Patch Rust dependencies:
```bash
cargo patch-crate
```

4. Start the development servers (auto-rebuilds Rust, Tailwind and TS):

```bash
npm run dev
```

For a release build:

```bash
npm run build
```

The output will be in `dist/`

You need to set up some env variables in `.env` to external services, and if you don't use `.env.prod`, you'd need to set up account-creation-service and other services in their respective directories in this repo.

Built with Leptos, TailwindCSS, ESBuild, and `near-min-api` (a wasm-ready crate built for this wallet).


## Maintenance status

The wallet is actively maintained and supported.


## Contributing

Contributions via PRs are not accepted and not monitored. Issues are not actively monitored either, use the Settings -> Live Chat for support or issues or feature suggestions for faster responses. For adding languages, DM t.me/EightEnthusiast, but since it adds latency to every update deployment, you need to always update the translations for every update within a week, otherwise the language will be removed. AI-generated translations are not accepted unless you're a native-level speaker and have reviewed them.
