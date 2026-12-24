---
id: output
title: "Output: a static bundle or a live server"
summary: scopic build writes a bundle that works offline; scopic serve recompiles as you edit.
---

The same IR goes two ways:

| Command | Crate | Result |
| --- | --- | --- |
| `scopic build` | `scopic-bundle` | A static folder, or **one HTML file** (`--single-file`), that opens from disk with no server and no network |
| `scopic serve` | `scopic-server` | A local server that watches the files, recompiles (latest wins) and pushes changed shards to the browser |
| `scopic check` | `scopic-cli` | Compile only: report diagnostics and drift, for CI |

The page you are reading is a `--single-file` bundle, built by GitHub Actions on
every push to `main`.

Bundles carry a strict Content Security Policy: no remote scripts, no network, and
embedded HTML runs in a sandboxed frame.

```{portal} output-code
:summary: The bundle emitter and the dev server's router
```

**Next:** in the browser, the {port}`shell <shell>` takes over.
