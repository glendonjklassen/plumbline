export function shippedBase(tag: string | null | undefined): string {
  const parts = (tag ?? "").toLowerCase().split(/[-_]/);
  const base = parts[0] ?? "";
  if (base !== "zh") return base;
  const rest = parts.slice(1);
  if (rest.includes("hant")) return "zht";
  if (rest.includes("hans")) return "zhs";
  return rest.some((r) => r === "tw" || r === "hk" || r === "mo") ? "zht" : "zhs";
}
