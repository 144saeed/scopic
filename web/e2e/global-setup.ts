import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(here, "../..");
export const OUT = join(here, ".out");

/** The `scopic` binary: `SCOPIC_BIN`, else the debug build. */
export function scopicBin(): string {
  const exe = process.platform === "win32" ? "scopic.exe" : "scopic";
  const bin = process.env.SCOPIC_BIN ?? join(REPO, "target", "debug", exe);
  if (!existsSync(bin)) {
    throw new Error(`no scopic binary at ${bin}: run \`cargo build -p scopic-cli\` or set SCOPIC_BIN`);
  }
  return bin;
}

const MAPS: Record<string, string> = {
  showcase: join(REPO, "examples", "showcase"),
  "golden-path": join(REPO, "fixtures", "maps", "golden-path"),
};

export default function globalSetup(): void {
  const bin = scopicBin();
  rmSync(OUT, { recursive: true, force: true });
  mkdirSync(OUT, { recursive: true });
  for (const [name, map] of Object.entries(MAPS)) {
    for (const [mode, args] of [
      ["folder", []],
      ["single", ["--single-file"]],
    ] as const) {
      execFileSync(bin, ["--map", map, "build", ...args, "--out", join(OUT, name, mode)], {
        stdio: "inherit",
      });
    }
  }
}
