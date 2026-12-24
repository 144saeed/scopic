---
id: drift
title: "Drift: has the code changed since review?"
summary: scop.lock records reviewed code; every compile compares against it.
---

A map is only useful while it matches the code. `scop.lock` records, for every
anchor, the hash of the code as it was when someone last reviewed the Port.
Every compile compares:

| State | Meaning |
| --- | --- |
| Fresh | Same code as reviewed (comments and formatting do not count) |
| Moved | Same code, found elsewhere |
| Changed | The code differs: re-read the Port, then `scopic check --ack <port>` |
| Broken | The symbol is gone |

`scopic-drift` is pure: it parses and writes the lock and compares hashes, but
never touches the disk. The CLI writes the lock, atomically.

```{portal} drift-code
:summary: The lock entry and the comparison
```

**Next:** everything is {port}`compiled into one IR <compile>`.
