# Contributing to GNS Contract

Thanks for helping improve Gonka Name Service.

## Development Setup

1. Install Rust toolchain and `wasm32-unknown-unknown` target:

```bash
rustup target add wasm32-unknown-unknown
```

2. Build contract:

```bash
RUSTFLAGS='-C link-arg=-s' cargo build --release --target wasm32-unknown-unknown --lib
```

3. Run tests:

```bash
cargo test
```

## Pull Request Guidelines

- Keep PRs focused and small when possible
- Add or update tests for behavior changes
- Do not include generated build output (`target/`, wasm artifacts unless explicitly needed)
- Avoid adding secrets, private keys, or mnemonics
- Document interface changes in `README.md`

## Commit Style

Use clear commit messages describing why the change is needed.

Examples:

- `fix name normalization in marketplace pagination`
- `add test coverage for reverse lookup on transfer`

## Reporting Bugs

For non-security bugs, open an issue with:

- expected behavior
- actual behavior
- steps to reproduce
- chain/network context if relevant

For security issues, follow `SECURITY.md` and do not post sensitive details publicly.

