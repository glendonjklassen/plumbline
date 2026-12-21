import { readFileSync } from "node:fs";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { DEFAULT_FONT, FONT_ALL_FILES, FONT_FILES } from "./src/engine/fonts.generated";

const fontPathsOf = (token: string): string[] =>
  Object.values(FONT_FILES[token]).filter((p): p is string => typeof p === "string");
const DEFAULT_FONT_PATHS: string[] = fontPathsOf(DEFAULT_FONT);
const ALL_FONT_PATHS: string[] = [...FONT_ALL_FILES];

const BUILD_ID = Date.now().toString(36);

function productionCsp(): string {
  const src = readFileSync(new URL("../../ops/hetzner/cloud-init.yaml", import.meta.url), "utf8");
  const line = /^\s*Content-Security-Policy "([^"]+)"$/m.exec(src);
  if (!line) throw new Error("ops/hetzner/cloud-init.yaml has no Content-Security-Policy line");
  return line[1];
}

export default defineConfig({
  base: "./",
  define: {
    __BUILD_ID__: JSON.stringify(BUILD_ID),
    __APP_VERSION__: JSON.stringify(process.env.PLUMBLINE_VERSION ?? "dev"),
  },
  plugins: [
    svelte(),
    {
      name: "plumbline-preload-fonts",
      transformIndexHtml(html: string) {
        return {
          html,
          tags: DEFAULT_FONT_PATHS.map((href) => ({
            tag: "link",
            attrs: {
              rel: "preload",
              href: `./${href}`,
              as: "font",
              type: "font/woff2",
              crossorigin: "anonymous",
            },
            injectTo: "head-prepend" as const,
          })),
        };
      },
    },
    {
      name: "plumbline-shell-manifest",
      generateBundle(_options, bundle) {
        const emitted = Object.keys(bundle).filter((n) => n !== "index.html");
        const publicFiles = [
          "fonts.css",
          "manifest.webmanifest",
          "icon.svg",
          "icon-192.png",
          "icon-512.png",
          "icon-maskable-512.png",
          "apple-touch-icon-180.png",
          ...ALL_FONT_PATHS,
        ];
        this.emitFile({
          type: "asset",
          fileName: "shell-manifest.json",
          source: JSON.stringify(
            { buildId: BUILD_ID, files: ["index.html", ...emitted, ...publicFiles].sort() },
            null,
            2,
          ),
        });
      },
    },
  ],
  build: {
    target: "es2022",
  },
  preview: {
    headers: { "Content-Security-Policy": productionCsp() },
  },
});
