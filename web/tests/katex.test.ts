// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import { renderTexInto, resetKatexLoaderForTests } from "../src/render/inlines";

afterEach(() => {
  resetKatexLoaderForTests();
  delete (window as { katex?: unknown }).katex;
  document.head.innerHTML = "";
  document.body.innerHTML = "";
});

describe("lazy KaTeX (§11.4)", () => {
  it("shows TeX source, then renders once the inline runtime is executed", async () => {
    // Inert holder as emitted by the single-file bundle; executing it defines window.katex.
    const holder = document.createElement("script");
    holder.type = "text/plain";
    holder.id = "scopic-rt-katex";
    holder.textContent =
      "window.katex = { render: (tex, el, o) => { el.textContent = (o.displayMode ? 'D:' : 'I:') + tex; } };";
    document.head.appendChild(holder);

    const a = document.createElement("span");
    const b = document.createElement("div");
    document.body.append(a, b);
    renderTexInto("x^2", a, false);
    renderTexInto("\\int f", b, true);

    // jsdom does not execute injected scripts, so emulate the runtime arriving.
    expect(document.head.querySelectorAll("script").length).toBe(2);
    expect(a.textContent).toBe("$x^2$");
    (window as unknown as { katex: unknown }).katex = {
      render: (tex: string, el: HTMLElement, o: { displayMode: boolean }) => {
        el.textContent = (o.displayMode ? "D:" : "I:") + tex;
      },
    };
    await Promise.resolve();
    await Promise.resolve();
    expect(a.textContent).toBe("I:x^2");
    expect(b.textContent).toBe("D:\\int f");
  });

  it("injects a src script for the static-folder / dev-server layout, only once", () => {
    const holder = document.createElement("script");
    holder.type = "text/plain";
    holder.id = "scopic-rt-katex";
    holder.dataset.src = "./rt/katex.min.js";
    document.head.appendChild(holder);
    renderTexInto("a", document.createElement("span"), false);
    renderTexInto("b", document.createElement("span"), false);
    const loaders = [...document.head.querySelectorAll("script")].filter((s) => s.src);
    expect(loaders.length).toBe(1);
    expect(loaders[0]?.getAttribute("src")).toBe("./rt/katex.min.js");
  });

  it("falls back to TeX source when no runtime is shipped", () => {
    const el = document.createElement("span");
    renderTexInto("y", el, false);
    expect(el.textContent).toBe("$y$");
  });
});
