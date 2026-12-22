export const metadataHeight = 26;

export function memoryGridLayout(gridWidth: number, viewportWidth: number) {
  const gap = Math.min(16, Math.max(8, viewportWidth * 0.012));
  const minColumn = Math.min(205, Math.max(134, viewportWidth * 0.17));
  const columns = Math.max(1, Math.floor((gridWidth + gap) / (minColumn + gap)));
  // The virtual row reserves space for both the photo and its metadata strip.
  const rowHeight = Math.max(0, (gridWidth - gap * (columns - 1)) / columns * 4 / 3) + metadataHeight;
  return { gap, columns, rowHeight };
}
