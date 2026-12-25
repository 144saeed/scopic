# scopic

**ScOpic** turns a codebase into a zoomable map: Markdown "Ports" that anchor real
symbols, checked for drift whenever the code changes, and built into a single HTML
file you can open anywhere.

**Live demo:** ScOpic's own map, built with ScOpic: https://144saeed.github.io/scopic/

```sh
pipx install scopic
scopic init      # scaffold a map for the current repository
scopic serve     # live preview
scopic build     # static Bundle in .scopic/dist
```

This package installs the native `scopic` executable (no Python API); `python -m scopic` runs it too.
Documentation, other installers and the source: https://github.com/144saeed/scopic
