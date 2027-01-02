import { defineConfig, webkit } from "@playwright/test";
import { existsSync } from "node:fs";

const OFFLINE_ON_WEBKIT = [
  /a warm boot never asks the network for the pack or the engine/,
  /the whole shell is stored after one visit/,
  /Settings can make the app completely offline/,
  /a stalled navigation still reaches the reader/,
  /a stalled network cannot hang the boot/,
  /checking for an update cannot poison the cached shell/,
];

function bundledWebkit(): boolean {
  try {
    return existsSync(webkit.executablePath());
  } catch {
    return false;
  }
}

const webkitBin = process.env.WEBKIT_BIN;
const haveWebkit = !!webkitBin || (!!process.env.CI && bundledWebkit());
const howToGetWebkit = "npx playwright install webkit, then point WEBKIT_BIN at a launcher for it";
if (!haveWebkit) {
  if (process.env.CI) {
    throw new Error(`The WebKit offline project has no browser to run in: ${howToGetWebkit}`);
  }
  console.warn(
    `playwright: no WebKit here, so the offline promise is only being checked on chromium. ${howToGetWebkit}`,
  );
}

export default defineConfig({
  testDir: "./e2e",
  timeout: 120_000,
  retries: process.env.CI ? 1 : 0,
  fullyParallel: true,
  workers: 4,
  use: {
    baseURL: "http://localhost:4173",
    storageState: {
      cookies: [],
      origins: [{ origin: "http://localhost:4173", localStorage: [{ name: "plumbline:starter", value: "off" }] }],
    },
  },
  projects: [
    {
      name: "chromium",
      use: {
        browserName: "chromium",
        launchOptions: { executablePath: process.env.CHROMIUM_BIN || undefined },
      },
    },
    ...(haveWebkit
      ? [
          {
            name: "webkit-offline",
            grep: OFFLINE_ON_WEBKIT,
            use: {
              browserName: "webkit" as const,
              launchOptions: { executablePath: webkitBin || undefined },
            },
          },
        ]
      : []),
  ],
  webServer: {
    command: "npm run preview",
    url: "http://localhost:4173",
    reuseExistingServer: !process.env.CI,
    timeout: 30_000,
  },
});
