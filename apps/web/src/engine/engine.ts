import { depotResponse } from "./depot";
import { assetUrl } from "./pack";
import { PERF } from "./perf";
import {
  ConsoleStdout,
  File,
  OpenFile,
  PreopenDirectory,
  WASI,
  type Directory,
} from "@bjorn3/browser_wasi_shim";

export interface WasmEngine {
  exports: Record<string, Function> & { memory: WebAssembly.Memory };
  inStr(s: string): number;
  freeStr(ptr: number): void;
  takeStr(ptr: number): string | null;
  withErrSlot<T>(f: (slot: number) => T): [T, string | null];
  setMeasure(measure: (text: string) => number): void;
  measureCalls(): number;
  measureFnptr: number;
}

const enc = new TextEncoder();
const dec = new TextDecoder();

export async function instantiate(homeRoot: Map<string, Directory | File>): Promise<WasmEngine> {
  const wasi = new WASI(
    [],
    ["HOME=/home", "XDG_CONFIG_HOME=/home/.config"],
    [
      new OpenFile(new File([])),
      ConsoleStdout.lineBuffered((l) => console.log(`[plumbline-ffi] ${l}`)),
      ConsoleStdout.lineBuffered((l) => console.error(`[plumbline-ffi] ${l}`)),
      new PreopenDirectory("/home", homeRoot),
    ],
    { debug: false },
  );

  let measure: (text: string) => number = (t) => t.length * 8;
  let measureCalls = 0;

  const wasmUrl = assetUrl(`plumbline_ffi.wasm?v=${__BUILD_ID__}`);
  const wasmRes = await depotResponse(wasmUrl);
  const source = await WebAssembly.compileStreaming(wasmRes.clone()).catch(async () =>
    WebAssembly.compile(await wasmRes.arrayBuffer()),
  );
  const instance = await WebAssembly.instantiate(source, {
    wasi_snapshot_preview1: wasi.wasiImport,
    plumbline: {
      plumbline_js_measure: (_ctx: number, ptr: number) => {
        if (PERF) measureCalls++;
        return measure(cstrAt(ptr));
      },
    },
  });
  const exports = instance.exports as WasmEngine["exports"];
  wasi.initialize(instance as Parameters<WASI["initialize"]>[0]);

  const bytes = () => new Uint8Array(exports.memory.buffer);

  function cstrAt(ptr: number): string {
    const b = bytes();
    let end = ptr;
    while (b[end] !== 0) end++;
    return dec.decode(b.subarray(ptr, end));
  }

  const allocLens = new Map<number, number>();
  function inStr(s: string): number {
    const utf8 = enc.encode(s);
    const ptr = (exports.plumbline_web_alloc as (n: number) => number)(utf8.length + 1);
    bytes().set(utf8, ptr);
    bytes()[ptr + utf8.length] = 0;
    allocLens.set(ptr, utf8.length + 1);
    return ptr;
  }
  function freeStr(ptr: number): void {
    const len = allocLens.get(ptr);
    if (len !== undefined) {
      allocLens.delete(ptr);
      (exports.plumbline_web_free as (p: number, n: number) => void)(ptr, len);
    }
  }
  function takeStr(ptr: number): string | null {
    if (!ptr) return null;
    const s = cstrAt(ptr);
    (exports.plumbline_string_free as (p: number) => void)(ptr);
    return s;
  }
  function withErrSlot<T>(f: (slot: number) => T): [T, string | null] {
    const slot = (exports.plumbline_web_alloc as (n: number) => number)(4);
    new DataView(exports.memory.buffer).setUint32(slot, 0, true);
    const result = f(slot);
    const errPtr = new DataView(exports.memory.buffer).getUint32(slot, true);
    (exports.plumbline_web_free as (p: number, n: number) => void)(slot, 4);
    return [result, errPtr ? takeStr(errPtr) : null];
  }

  return {
    exports,
    inStr,
    freeStr,
    takeStr,
    withErrSlot,
    setMeasure(m) {
      measure = m;
    },
    measureCalls: () => measureCalls,
    measureFnptr: (exports.plumbline_web_measure_fnptr as () => number)(),
  };
}
