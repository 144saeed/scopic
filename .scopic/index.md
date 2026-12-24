---
id: index
title: How ScOpic works
summary: A live map of ScOpic's own code.
---

This is a live map of ScOpic's own code. **Tap a box to go inside**, then **Up** to
come back.

:::{diagram}
:lang: mermaid
:caption: From your repository to the page you are reading: every box zooms in
:portals: inputs -> inputs, parse -> parse, anchors -> anchors, drift -> drift, compile -> compile, output -> output, shell -> shell
flowchart TB
  inputs["Inputs<br/>Markdown Ports beside the code"]
  parse["Parse<br/>MyST into a syntax tree"]
  anchors["Anchor<br/>find the code each Port points at"]
  drift["Drift<br/>has that code changed since review?"]
  compile["Compile<br/>one JSON IR for the whole map"]
  output["Output<br/>a static bundle or a live server"]
  shell["Shell<br/>the zoomable page in the browser"]
  inputs --> parse --> anchors --> drift --> compile --> output --> shell
:::

:::{note}
:title: Checked against the code
Every code excerpt in this map is anchored to a real symbol. CI runs
`scopic check --deny warnings` on each pull request, so the map fails the build
when the code it shows changes and nobody has reviewed the change.
:::

**Another example:** [the heat equation, from equation to code](https://144saeed.github.io/scopic/heat/),
a small solver whose map links each equation to the code that implements it.
