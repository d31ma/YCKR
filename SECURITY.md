# Security Policy

## Supported versions

YCKR has no release yet. Security fixes go to the `develop` branch. Older commits get no fixes.

## Report a vulnerability

Do not open a public issue or pull request for a security problem.

Use GitHub's
[private vulnerability reporting form](https://github.com/d31ma/YCKR/security/advisories/new).
Only the maintainers can read the report.

Please include:

- the commit, the operating system and the crate;
- what an attacker can do, and what the attacker needs first;
- small steps that show the problem;
- whether the problem is already public.

Do not send real passwords, keys, tokens or personal data.

## What is in scope

- The launcher: downloads, checksum checks, version pins, the cache and the start of other programs.
- The installers `install.sh` and `install.ps1`.
- The crates: safe paths, configuration, secret and host checks, the HTTP base and the protocol between tools.
- The project's dependencies, when YCKR uses the vulnerable part.

Report a problem in one of the tools to the repository of that tool.
