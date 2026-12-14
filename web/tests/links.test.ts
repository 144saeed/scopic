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
