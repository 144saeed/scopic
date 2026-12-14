# Fixtures

| Path | Purpose |
| --- | --- |
| `maps/minimal/` | Smallest valid map: one Root Port, no target code. |
| `maps/golden-path/` | Hand-authored map exercising every M1 feature (topology, cards, MyST subset, math & numbering, `{eq}`/`{ref}`/`{port}`/`{sym}`, anchors with `:implements:`, footnotes, raw HTML, frontmatter links). Its target is `repos/golden-path/` via `[target].path`. |
| `maps/pathological/` | Broken on purpose: every compile must still succeed and report the problems as diagnostics (AP-8). |
| `golden/<map>/` | Expected IR (`manifest.json`, `ports/*.json`) and `diagnostics.txt` per map. |

The snapshots are checked by `cargo test -p scopic-testkit --test fixtures`. After an
intended change, regenerate them with:

```sh
SCOPIC_BLESS=1 cargo test -p scopic-testkit --test fixtures
```

and review the diff like any other code change.
