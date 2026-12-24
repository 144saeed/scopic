# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub:
**[Report a vulnerability](https://github.com/144saeed/scopic/security/advisories/new)**
(the repository's Security tab → "Report a vulnerability"). Do not open a public issue.

Include what you found, how to reproduce it, and the output of `scopic version`. You
will get an answer within a week; fixes are released as soon as they are ready and
credited in the advisory unless you prefer otherwise.

## Supported versions

Before 1.0, only the latest release receives security fixes.

## Scope

ScOpic is designed so that:

- `scopic serve` listens on `127.0.0.1` only, answers only to `localhost` addresses
  (DNS rebinding), and accepts its live-update socket only from its own page.
- The target repository is never written; `scop.lock`, `scop.toml` and Port files are
  written only by explicit commands.
- Bundles make no network requests (`connect-src 'none'`); the only scripts they run
  are the viewer, its embedded runtimes and `{embed}` content, which runs in an
  opaque-origin sandbox without network access.
- Raw HTML and SVG in maps are sanitised; Markdown links are limited to `http(s)`,
  `mailto:` and fragments.
- No telemetry.

A way around any of these is a vulnerability. Maps are trusted like source code: a
map can show any file of the target repository, so build Bundles only from maps you
trust.
