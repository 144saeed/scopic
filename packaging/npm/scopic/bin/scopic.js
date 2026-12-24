#!/usr/bin/env node
// `scopic` launcher (§16.4): runs the native binary from the platform package npm
// installed as an optional dependency. No postinstall step and no downloads, so it
// works with --ignore-scripts, offline caches and proxies.
"use strict";

const { spawnSync } = require("node:child_process");
const path = require("node:path");

// Linux binaries are static (musl), so one package per CPU serves glibc and musl.
// Platform packages live in the `@scopic-cli` scope (§16.4 v1.23).
const PACKAGES = {
  "linux-x64": "@scopic-cli/linux-x64",
  "linux-arm64": "@scopic-cli/linux-arm64",
  "darwin-x64": "@scopic-cli/darwin-x64",
  "darwin-arm64": "@scopic-cli/darwin-arm64",
  "win32-x64": "@scopic-cli/win32-x64",
  "win32-arm64": "@scopic-cli/win32-arm64",
};

function binaryPath() {
  const key = `${process.platform}-${process.arch}`;
  const pkg = PACKAGES[key];
  if (!pkg) {
    fail(
      `no prebuilt scopic for ${key}. Other ways to install: ` +
        "https://github.com/144saeed/scopic#install (or, with Rust: " +
        "`cargo install --git https://github.com/144saeed/scopic --locked scopic-cli`).",
    );
  }
  let dir;
  try {
    dir = path.dirname(require.resolve(`${pkg}/package.json`));
  } catch {
    fail(
      `the platform package ${pkg} is not installed. It is an optional dependency of ` +
        "scopic: reinstall without --no-optional / --omit=optional.",
    );
  }
  return path.join(dir, "bin", process.platform === "win32" ? "scopic.exe" : "scopic");
}

function fail(message) {
  process.stderr.write(`scopic: ${message}\n`);
  process.exit(1);
}

const result = spawnSync(binaryPath(), process.argv.slice(2), { stdio: "inherit" });
if (result.error) fail(result.error.message);
if (result.signal) {
  // Re-raise the signal so the parent sees the same termination.
  process.kill(process.pid, result.signal);
} else {
  process.exit(result.status ?? 1);
}
