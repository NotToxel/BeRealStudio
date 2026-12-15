import { countryLabel } from './countryFlags';
import type { ExplorerMemory } from './types';

export interface LocatedMemory {
  memory: ExplorerMemory;
  latitude: number;
  longitude: number;
}

export interface MemoryPlace {
  name: string;
  count: number;
  memories: LocatedMemory[];
  value: string | null;
}

export type PlaceLevel = 'country' | 'city' | 'suburb';

export function getLocatedMemories(memories: ExplorerMemory[]): LocatedMemory[] {
  return memories.flatMap((memory) => {
    const latitude = memory.location?.latitude;
    const longitude = memory.location?.longitude;
    return typeof latitude === 'number' && typeof longitude === 'number' &&
      Number.isFinite(latitude) && Number.isFinite(longitude) &&
      latitude >= -90 && latitude <= 90 && longitude >= -180 && longitude <= 180
      ? [{ memory, latitude, longitude }]
      : [];
  });
}

export function getMemoryPlaces(memories: LocatedMemory[], level: PlaceLevel = 'city'): MemoryPlace[] {
  const groups = new Map<string, LocatedMemory[]>();
  for (const item of memories) {
    const value = (level === 'country' ? countryLabel(item.memory.country) : item.memory[level]?.trim()) || null;
    const group = groups.get(value ?? '') ?? [];
    group.push(item);
    groups.set(value ?? '', group);
  }
  const missingLabel = level === 'country' ? 'Unknown country' : level === 'city' ? 'Unknown city' : 'No suburb name';
  return [...groups.entries()]
    .map(([value, items]) => ({ name: value || missingLabel, value: value || null, count: items.length, memories: items }))
    .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
}

// Normalise wrapped longitudes so bounds crossing the antimeridian still include points.
export function isInsideMapBounds(
  item: LocatedMemory,
  west: number,
  south: number,
  east: number,
  north: number,
): boolean {
  if (item.latitude < south || item.latitude > north) return false;
  if (east - west >= 360) return true;
  const longitude = ((item.longitude - west) % 360 + 360) % 360 + west;
  return longitude <= east;
}

export function getMemoryCover(memory: ExplorerMemory): string | undefined {
  const isImage = (path?: string) => path && !/\.(mp4|mov|m4v|webm)(\?|$)/i.test(path);
  return (isImage(memory.primaryPath) && memory.primaryPath) ||
    (isImage(memory.secondaryPath) && memory.secondaryPath) || undefined;
}

export interface PinCandidate {
  key: string;
  x: number;
  y: number;
  count: number;
  takenAt: string;
  selected: boolean;
  hasPhoto: boolean;
}

export interface MapObstacle { x: number; y: number; radius: number }

// Match the 96 × 128 photo frame and 13px pointer in MemoriesMap.
// Reserve every clickable dot and cluster before placing any photos.
export function layoutMapPins(points: PinCandidate[], clusters: MapObstacle[], width: number, height: number,
  previous: ReadonlyMap<string, number> = new Map(),
) {
  const placements = new Map<string, number>();
  const obstacles = [...clusters, ...points.map(({x, y}) => ({x, y, radius: 8}))];
  const occupied: { x: number; y: number }[] = [];
  const ordered = points.filter(p => p.hasPhoto).sort((a, b) =>
    Number(b.selected) - Number(a.selected) || b.count - a.count ||
    b.takenAt.localeCompare(a.takenAt) || a.key.localeCompare(b.key));
  for (const point of ordered) {
    const {x, y} = point;
    if (x < -16 || x > width + 16 || y < -16 || y > height + 16) continue;
    // A selected location can still be part of a cluster at this zoom.
    // Keep the same side during a pan. New pins prefer the side with room.
    const offsets = y < 120 ? [13, -13] : [-13, 13];
    if (point.selected) offsets.push(-56, 56);
    const last = previous.get(point.key);
    if (last !== undefined && offsets.includes(last)) {
      offsets.splice(offsets.indexOf(last), 1);
      offsets.unshift(last);
    }
    for (const offset of offsets) {
      const cy = y + offset + Math.sign(offset) * 64;
      if (cy < -16 || cy > height + 16) continue;
      if (occupied.some(p => Math.abs(x - p.x) < 108 && Math.abs(cy - p.y) < 140)) continue;
      if (obstacles.some(p => Math.abs(x - p.x) < 52 + p.radius && Math.abs(cy - p.y) < 68 + p.radius)) continue;
      occupied.push({x, y: cy});
      placements.set(point.key, offset);
      break;
    }
  }
  return placements;
}
