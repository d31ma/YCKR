# YCKR

YCKR is the shared Rust foundation of a family of developer tools.
It holds the code that more than one tool needs: source readers, machine contracts, error codes,
command-line helpers and an HTTP base.
It also holds `yckr`, the small launcher that downloads, checks and starts the tools.

| Tool | Launcher flag | What it does |
| --- | --- | --- |
| [KWYCKR](https://github.com/d31ma/KWYCKR) | `yckr --kw` | Frontend: pages in the browser and as apps |
| [KYCKR](https://github.com/d31ma/KYCKR) | `yckr --k` | Backend: REST controllers in many languages |
| [BYCKR](https://github.com/d31ma/BYCKR) | `yckr --b` | Storage: a document store in one program |

## State

**Not released yet.** There is no release to install and no crate on crates.io.
Interfaces can change at any time.

- KWYCKR and KYCKR use the crates through git, pinned to one exact commit.
- `install.sh` and `install.ps1` stop with a message until the first release, because no version is pinned in them.
- To try the launcher now, build it from source (see below).

If you use a crate, pin a full commit id:

```toml
[dependencies]
yckr-diagnostics = { git = "https://github.com/d31ma/YCKR", rev = "<full commit id>" }
```

## Crates

| Crate | What it is for |
| --- | --- |
| [`yckr`](crates/yckr) | The launcher program. It downloads, verifies, caches and starts the engine of each tool. |
| [`yckr-core`](crates/yckr-core) | Shared base types and rules: language readers, app configuration, safety checks, caches and child processes. |
| [`yckr-source`](crates/yckr-source) | Rules that read, check and lower application source code in every supported language. |
| [`yckr-contracts`](crates/yckr-contracts) | The versioned machine contracts: JSON Schemas, their Rust types and the release version rule. |
| [`yckr-diagnostics`](crates/yckr-diagnostics) | Stable diagnostic types and error-code validation. |
| [`yckr-serve`](crates/yckr-serve) | The protocol between frontend and backend, and the HTTP base that both share. |
| [`yckr-cli`](crates/yckr-cli) | Command-line helpers: shutdown signals, restarts, test output and failures. |
| [`yckr-engine-cli`](crates/yckr-engine-cli) | A near copy of `yckr-cli`. KWYCKR and KYCKR do not use it; use `yckr-cli` in new code. |
| [`yckr-duplication`](crates/yckr-duplication) | Finds repeated blocks of code. |

Other folders:

- [`api`](api/README.md): the source of the machine contracts.
- [`docs/adr`](docs/adr): design decisions. [`docs/release-notes`](docs/release-notes): notes for each change.
- [`website`](website): the project site.

## Build

You need Git and [rustup](https://rustup.rs). Rustup installs the Rust version that `rust-toolchain.toml` names.

```bash
git clone --branch develop https://github.com/d31ma/YCKR.git
cd YCKR
cargo build --workspace --locked
cargo run --bin yckr --locked -- --version
```

To save a build of `yckr` in a folder without a clone, name the Rust version yourself:

```bash
RUSTUP_TOOLCHAIN=1.97.1 cargo install --git https://github.com/d31ma/YCKR --rev <full commit id> --locked --root <folder> --bin yckr yckr
```

Outside a clone, rustup does not read `rust-toolchain.toml` and uses your default Rust version.
Use the version that `rust-toolchain.toml` names in that commit.

## Test

Install [cargo-nextest](https://nexte.st) first. Test one crate:

```bash
cargo nextest run -p yckr-diagnostics --locked
```

Test everything:

```bash
cargo nextest run --workspace --all-features --locked
```

Many tests in `yckr-source` start the compilers and interpreters of other languages, such as Node.js, Go and .NET.
The full run takes much longer than the test of one crate.
[CONTRIBUTING.md](CONTRIBUTING.md) lists the other checks.

## Contribute

Work starts from the `develop` branch and goes back to `develop`. `main` holds releases only.
Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) first.

## Security

Do not open a public issue for a security problem. [SECURITY.md](SECURITY.md) says how to report it in private.

## License

[MIT](LICENSE)
