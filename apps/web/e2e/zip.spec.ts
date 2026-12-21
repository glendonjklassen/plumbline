import { test } from "@playwright/test";

import { zipCases } from "./zip-cases";

for (const c of zipCases) test(`zip: ${c.name}`, c.run);
