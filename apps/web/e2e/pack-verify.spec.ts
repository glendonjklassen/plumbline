import { test, expect } from "@playwright/test";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { verifierFor } from "../src/engine/pack";

const raw = new TextEncoder().encode(JSON.stringify({ format: "x", body: "y".repeat(4096) }));
const sha16 = (b: Uint8Array) => createHash("sha256").update(b).digest("hex").slice(0, 16);
const file = { path: "data/example.json", hash: sha16(raw), gzBytes: 0, stage: "study" } as any;

test("a pack download is refused unless it matches its manifest hash", async () => {
  const verify = verifierFor(file)!;
  expect(verify, "a hashed file must get a verifier").toBeTruthy();

  let kept: Uint8Array | undefined;
  await verifierFor(file, (r) => (kept = r))!(new Uint8Array(gzipSync(raw)));
  expect(kept && Buffer.from(kept).equals(Buffer.from(raw)), "the good file's bytes come back unzipped").toBe(true);

  const truncated = new Uint8Array(gzipSync(raw)).subarray(0, 40);
  await expect(verify(truncated), "a truncated download was accepted").rejects.toThrow();

  const portal = new TextEncoder().encode("<html><body>Sign in to the Wi-Fi</body></html>");
  await expect(verify(portal), "an HTML page served 200 was accepted").rejects.toThrow(/did not match its hash/);

  expect(verifierFor({ ...file, hash: undefined }), "a file with no hash has nothing to check").toBeUndefined();
});
