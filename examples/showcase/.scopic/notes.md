---
id: notes
title: Notes & open questions
summary: Things a reader might ask next.
parent: index
aliases: [faq]
---

<details>
<summary><b>Could we use an implicit scheme?</b></summary>
<p>Yes: Crank–Nicolson is unconditionally stable, at the cost of solving a
tridiagonal system each step.</p>
</details>

<details>
<summary><b>What about two dimensions?</b></summary>
<p>The same idea works with a five-point stencil; the limit becomes
<code>r ≤ 1/4</code>.</p>
</details>

Back to the {port}`overview <index>`.
