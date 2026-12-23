# Contributing to YCKR

Thank you for your help. Other tools build on these crates, so small and well-tested changes are best.

## Before you start

- For a bug, open an issue with the steps, the result you expected and the result you got.
- For a larger change, open an issue first, so we can agree on the design.
- For a security problem, follow [SECURITY.md](SECURITY.md). Do not open an issue.

## Branches

- Start from `develop`: `git switch -c fix/<name> origin/develop` or `git switch -c feat/<name> origin/develop`.
- Open the pull request against `develop`, not `main`. `main` holds releases only.
- Do not rewrite a branch after you pushed it.

## Checks

You need rustup, [cargo-nextest](https://nexte.st) and [cargo-deny](https://github.com/EmbarkStudios/cargo-deny).
There is no automatic check on pull requests today, so run these commands before you push:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked
```

Run the tests of the crate you changed, for example:

```bash
cargo nextest run -p yckr-diagnostics --locked
```

Some files need one more check:

| When you change | Run | It needs |
| --- | --- | --- |
| `Cargo.toml` or `Cargo.lock` | `cargo deny check advisories bans licenses sources` | cargo-deny |
| `scripts/release/` | `node --test scripts/release/release-version.test.mjs` | Node.js |
| `install.sh` or `install.ps1` | `sh scripts/install/test-install.sh` | a POSIX shell |
| the browser runtime in `crates/yckr-source/src/behavior/` | `node scripts/behavior-runtime-test.mjs` | Node.js |

## Code

- Add a test for each change of behaviour.
- Keep one main type in each file, and name the file after it.
- Use plain English words in names and messages.
- The machine contracts in `api/` have their own rules. Read [api/README.md](api/README.md) before you change one.
- Write down an important design decision in `docs/adr/`.
- When users of the crates must know about a change, add a note in `docs/release-notes/`.
- Never commit a password, a key, a token or personal data.

## License

Your contribution is under the [MIT License](LICENSE), like the rest of the project.
