export function normalizeRecapFontSize(value: number): number {
  return Number.isFinite(value) ? Math.min(200, Math.max(30, Math.round(value))) : 100;
}
