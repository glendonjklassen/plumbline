#!/usr/bin/env node
import { copyFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../../..");
const src = join(repo, "target/wasm32-wasip1/release/plumbline_ffi.wasm");
const dst = join(here, "../public/plumbline_ffi.wasm");
copyFileSync(src, dst);
console.log(`copied plumbline_ffi.wasm (${(statSync(dst).size / 1048576).toFixed(1)}MB)`);
