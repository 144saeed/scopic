// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { isSafeHref, renderInlines } from "../src/render/inlines";

describe("link allowlist (§14.4)", () => {
  it("accepts only http(s), mailto and # fragments", () => {
    for (const ok of ["https://x.org", "HTTP://x.org", "mailto:a@b.c", "#/solver", " https://x.org "]) {
      expect(isSafeHref(ok), ok).toBe(true);
    }
    for (const bad of [
      "javascript:alert(1)",
      "JaVaScRiPt:alert(1)",
      " javascript:alert(1)",
      "java\tscript:alert(1)",
      "data:text/html,<script>",
      "vbscript:x",
      "//evil.example",
      "other.md",
      "",
    ]) {
      expect(isSafeHref(bad), bad).toBe(false);
    }
  });

  it("renders a disallowed link as inert text, never as <a>", () => {
    const host = document.createElement("p");
    renderInlines(
      [
        {
          type: "link",
          href: "javascript:alert(1)",
          title: null,
          children: [{ type: "text", text: "click" }],
        },
      ],
      host,
    );
    expect(host.querySelector("a")).toBeNull();
    expect(host.textContent).toBe("click");
  });
});

describe("unresolved inline (G-5)", () => {
  it("shows the referenced diagnostic's code, message and location", () => {
    const host = document.createElement("p");
    renderInlines([{ type: "unresolved", text: "nowhere", diagnostic: 1 }], host, {
      diagnostics: [
        { code: "SCOP-I203", severity: "hint", message: "implicit id", port: null, block: null, span: null, help: null, related: [] },
        {
          code: "SCOP-R401",
          severity: "error",
          message: "unknown Port reference `nowhere`",
          port: "index",
          block: null,
          span: { file: "index.md", origin: "map", line: 3, col: 5, end_line: 3, end_col: 20 },
          help: null,
          related: [],
        },
      ],
    });
    const span = host.querySelector(".sc-unresolved") as HTMLElement;
    expect(span.textContent).toBe("nowhere");
    expect(span.title).toBe("[SCOP-R401] unknown Port reference `nowhere` (index.md:3)");
  });
});
