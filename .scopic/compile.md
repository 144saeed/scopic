---
id: compile
title: "Compile: one JSON IR for the whole map"
summary: scopic-engine is a pure function from map, code and lock to MapIR and PortIR.
---

`scopic-engine` ties the earlier steps together. It is a **pure function**: the
same map, code and lock always give the same output, byte for byte.

:::{diagram}
:lang: mermaid
:caption: What goes into a compile and what comes out
flowchart TB
  config["scop.toml"] --> engine["compile()"]
  ports["Port files"] --> engine
  source["Source code"] --> engine
  lock["scop.lock"] --> engine
  engine --> manifest["MapIR<br/>the tree of Ports"]
  engine --> shards["PortIR<br/>one shard per Port"]
  engine --> diags["Diagnostics"]
:::

The output is a versioned JSON contract (`scopic-ir`): a small **manifest** with
the tree of Ports, and one **shard** per Port with its rendered blocks. Rust types
generate the TypeScript types and JSON Schemas, so the shell and the engine cannot
disagree about the format.

Directives are rendered here by `scopic-render`: code slices are highlighted,
diagrams and plots checked, embeds sandboxed.

```{portal} compile-code
:summary: The compile function, its inputs and outputs
```

**Next:** the IR is {port}`written out or served <output>`.
