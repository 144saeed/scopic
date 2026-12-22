/**
 * Shortcut help dialog (§12.8 `?`) with the motion setting (§12.6.7). A native
 * `<dialog>`: modal, closes on `Esc`, and focus returns to where it was.
 */
import { MOTION_SETTINGS, type MotionSetting } from "../motion/prefs";

/** Keys the shell handles (§12.8). Trail keys and `/` arrive with those features. */
export const SHORTCUTS: ReadonlyArray<readonly [string, string]> = [
  ["Tab / Shift+Tab", "Move between cards, links and controls"],
  ["Enter / Space", "Open the focused card (zoom in, or jump to a related Port)"],
  ["Backspace / U", "Up to the parent Port"],
  ["Alt+← / Alt+→", "Back / Forward"],
  ["Home", "Root of the map"],
  ["F", "Full screen on / off"],
  ["?", "This help"],
  ["Esc", "Close this help"],
];

const LABELS: Record<MotionSetting, string> = {
  system: "Follow system setting",
  reduced: "Reduced (crossfade only)",
  full: "Full (zoom animations)",
};

export interface HelpDialog {
  el: HTMLDialogElement;
  open(): void;
  close(): void;
  readonly isOpen: boolean;
}

export function createHelpDialog(
  current: () => MotionSetting,
  onMotion: (s: MotionSetting) => void,
): HelpDialog {
  const dialog = document.createElement("dialog");
  dialog.className = "sc-help";
  dialog.setAttribute("aria-labelledby", "sc-help-title");

  const h = document.createElement("h2");
  h.id = "sc-help-title";
  h.textContent = "Keyboard shortcuts";
  dialog.appendChild(h);

  const table = document.createElement("table");
  table.className = "sc-help-keys";
  const tbody = document.createElement("tbody");
  for (const [keys, what] of SHORTCUTS) {
    const tr = document.createElement("tr");
    const th = document.createElement("th");
    th.scope = "row";
    for (const [i, k] of keys.split(" / ").entries()) {
      if (i > 0) th.append(" / ");
      const kbd = document.createElement("kbd");
      kbd.textContent = k;
      th.appendChild(kbd);
    }
    const td = document.createElement("td");
    td.textContent = what;
    tr.append(th, td);
    tbody.appendChild(tr);
  }
  table.appendChild(tbody);
  dialog.appendChild(table);

  const fs = document.createElement("fieldset");
  fs.className = "sc-help-motion";
  const legend = document.createElement("legend");
  legend.textContent = "Motion";
  fs.appendChild(legend);
  const radios: HTMLInputElement[] = [];
  for (const s of MOTION_SETTINGS) {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "sc-motion";
    input.value = s;
    input.addEventListener("change", () => {
      if (input.checked) onMotion(s);
    });
    radios.push(input);
    label.append(input, ` ${LABELS[s]}`);
    fs.appendChild(label);
  }
  dialog.appendChild(fs);

  const close = document.createElement("button");
  close.type = "button";
  close.className = "sc-help-close";
  close.textContent = "Close";
  close.addEventListener("click", () => api.close());
  dialog.appendChild(close);

  let opener: HTMLElement | null = null;
  dialog.addEventListener("close", () => {
    opener?.focus?.({ preventScroll: true });
    opener = null;
  });

  const api: HelpDialog = {
    el: dialog,
    open() {
      if (api.isOpen) return;
      const setting = current();
      for (const r of radios) r.checked = r.value === setting;
      opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
      close.focus();
    },
    close() {
      if (!api.isOpen) return;
      if (typeof dialog.close === "function") dialog.close();
      else {
        dialog.removeAttribute("open");
        dialog.dispatchEvent(new Event("close"));
      }
    },
    get isOpen() {
      return dialog.hasAttribute("open");
    },
  };
  return api;
}
