import { expect, type Page } from "@playwright/test";

export async function settleBackground(page: Page): Promise<void> {
  let seen = -1;
  await expect
    .poll(
      async () => {
        const { n, warmed } = await page.evaluate(async () => {
          const trace = ((await (window as any).__plumbline.rpc.bootTrace()) ?? []) as [string, number][];
          return { n: trace.length, warmed: trace.some(([label]) => label.startsWith("warm step")) };
        });
        const settled = n === seen && warmed;
        seen = n;
        return settled;
      },
      { timeout: 120_000, intervals: [1500] },
    )
    .toBe(true);
}
