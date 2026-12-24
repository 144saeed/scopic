/**
 * §17.4 E2E and accessibility suite (M9b). Builds the showcase and the golden-path
 * fixture with the `scopic` binary (global setup), then drives the Bundles from
 * `file://` and a live `scopic serve`.
 *
 * Chromium runs everything; Firefox and WebKit run the cross-browser checks
 * (`@cross`). Locally, `SCOPIC_E2E_CHROME=/path/to/chrome` uses an installed Chrome
 * instead of Playwright's Chromium.
 */
import { defineConfig, devices } from "@playwright/test";

const chrome = process.env.SCOPIC_E2E_CHROME;

export default defineConfig({
  testDir: "e2e",
  testMatch: "**/*.e2e.ts",
  globalSetup: "./e2e/global-setup.ts",
  outputDir: "e2e/.results",
  timeout: 60_000,
  expect: { timeout: 10_000 },
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  // One retry on CI: the live-update test (§12.11) has failed once on a race between
  // the update and the scroll anchor (PR #54). Playwright still reports it as flaky.
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["list"], ["github"]] : "list",
  use: { viewport: { width: 1100, height: 850 } },
  projects: [
    {
      name: "chromium",
      grepInvert: /@mobile/,
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 1100, height: 850 },
        ...(chrome ? { launchOptions: { executablePath: chrome, args: ["--no-sandbox"] } } : {}),
      },
    },
    {
      name: "firefox",
      grep: /@cross/,
      use: { ...devices["Desktop Firefox"], viewport: { width: 1100, height: 850 } },
    },
    {
      name: "webkit",
      grep: /@cross/,
      use: { ...devices["Desktop Safari"], viewport: { width: 1100, height: 850 } },
    },
    {
      // §17.4 v1.17: iOS browsers are all WebKit; taps on a phone-sized screen.
      name: "iphone",
      grep: /@mobile/,
      use: { ...devices["iPhone 13"] },
    },
  ],
});
