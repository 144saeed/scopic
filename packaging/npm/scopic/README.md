# scopic

**ScOpic** turns a codebase into a zoomable map: Markdown "Ports" that anchor real
symbols, checked for drift whenever the code changes, and built into a single HTML
file you can open anywhere.

**Live demo:** ScOpic's own map, built with ScOpic: https://144saeed.github.io/scopic/

```sh
npx scopic init      # scaffold a map for the current repository
npx scopic serve     # live preview
npx scopic build     # static Bundle in .scopic/dist
```

Or install it once with `npm install -g scopic`. The package runs the native `scopic`
executable for your platform (installed as an optional dependency; no postinstall
script, no downloads). Documentation, other installers and the source:
https://github.com/144saeed/scopic
