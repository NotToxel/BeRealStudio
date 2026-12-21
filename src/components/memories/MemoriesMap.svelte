<script lang="ts">
  import { fetchResource } from '$lib/network';
  import { currentView } from '$lib/stores';
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount, onDestroy } from 'svelte';
  import * as maplibregl from 'maplibre-gl';
  import type { GeoJSONSource, Marker } from 'maplibre-gl';
  import mapWorkerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import { activeExplorerView, explorerFilter, filteredMemories, mapFocusMemory, getMediaDataUrl, getSafeImageSrc, openFeedAt, openContextMenu, visualQuery, memoryHeaderSettings, memoryWeekday } from '$lib/memoriesStore';
  import { zoneMatchesCircle, type ZonePoint, layoutMapPins, type MapObstacle, type PinCandidate, getLocatedMemories, getMemoryCover, getMemoryPlaces, type LocatedMemory, type MemoryPlace, type PlaceLevel } from '$lib/memoriesMap';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import SquareCheck from 'lucide-svelte/icons/square-check';
  import { lastSelectedMemoryId, selectedMemoryIds, toggleMemorySelection, toggleMemoryGroup, selectMemoryRange } from '$lib/memoriesStore';
  import Lasso from 'lucide-svelte/icons/lasso';
  import Check from 'lucide-svelte/icons/check';
  import MapZone from './MapZone.svelte';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Slider from '../Slider.svelte';
  import Toggle from '../Toggle.svelte';
  import Navigation from 'lucide-svelte/icons/navigation-2';
  import Plus from 'lucide-svelte/icons/plus';
  import Minus from 'lucide-svelte/icons/minus';
  import Layers from 'lucide-svelte/icons/layers';
  import Scan from 'lucide-svelte/icons/scan';
  import X from 'lucide-svelte/icons/circle-x';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import MemoryMapThumbnail from './MemoryMapThumbnail.svelte';
  import MapLoadStatus from './MapLoadStatus.svelte';

  type PointGroup = { key: string; items: LocatedMemory[]; latitude: number; longitude: number };
  const OFFLINE_STYLE: maplibregl.StyleSpecification = {
    version: 8,
    name: 'BeReal Studio offline overview',
    sources: { countries: { type: 'geojson', data: '/world-countries.geojson' } },
    layers: [
      { id: 'sea', type: 'background', paint: { 'background-color': '#121b2b' } },
      { id: 'land', type: 'fill', source: 'countries', paint: { 'fill-color': '#10415b' } },
      { id: 'boundaries', type: 'line', source: 'countries', paint: { 'line-color': '#597486', 'line-opacity': 0.36, 'line-width': 0.7 } },
    ],
  };
  const KEY_STORAGE = 'bereal_maptiler_key';
  const DETAIL_STORAGE = 'bereal_map_detail_enabled';
  let selectionRequest = 0;
  let panelWidth = 0;
  let panelScroll: HTMLDivElement;

  const MEMORY_FOCUS_ZOOM = 15;
  const MAP_MAX_ZOOM = 18;

  let container: HTMLDivElement;
  let map: maplibregl.Map | null = null;
  let markers = new Map<string, Marker>();
  let clusterMarkers = new Map<number, Marker>();
  let groupedPoints = new Map<string, PointGroup>();
  let sourceItems: LocatedMemory[] | undefined;
  let visibleItems: LocatedMemory[] = [];
  let selectedGroup: PointGroup | null = null;
  let panelMode: 'nearby' | 'places' | 'group' | 'checked' = 'nearby';
  let visibleGroupCount = 40;
  let panelOpen = true;
  type MapMenu = 'settings' | 'camera' | 'layers';
  let menu: MapMenu | null = null;
  // Follow selection changes from the grid, context menu, map pins and zones.
  // Select and Done can override this until the next selection change.
  $: selecting = $selectedMemoryIds.size > 0;

  function toggleMenu(name: MapMenu) {
    menu = menu === name ? null : name;
  }

  function dismissMenu(event: PointerEvent) {
    if (menu && event.target instanceof Element && !event.target.closest('.map-tile-settings, [data-map-menu]')) {
      menu = null;
    }
  }

  function turnCompass(event: PointerEvent) {
    const dial = event.currentTarget as HTMLElement;
    if (event.type === 'pointerdown') {
      if (event.button !== 0) return;
      dial.setPointerCapture(event.pointerId);
    }
    if (!dial.hasPointerCapture(event.pointerId)) return;
    const rect = dial.getBoundingClientRect();
    const x = event.clientX - rect.left - rect.width / 2;
    const y = event.clientY - rect.top - rect.height / 2;
    if (Math.hypot(x, y) > 6) map?.setBearing(Math.round(Math.atan2(-x, -y / Math.cos(pitch * Math.PI / 180)) * 180 / Math.PI));
  }

  function isSelectionClick(event: MouseEvent) {
    return selecting || event.ctrlKey || event.metaKey || event.shiftKey;
  }

  const groupHint = 'Ctrl/⌘-click to select or deselect the whole group';

  function toggleGroup(items: LocatedMemory[]) {
    if (items.length === 1) toggleMemorySelection(items[0].memory.id);
    else toggleMemoryGroup(items.map(item => item.memory));
  }

  function handleGroupClick(event: MouseEvent, items: LocatedMemory[], browse: () => void) {
    if (event.ctrlKey || event.metaKey) {
      event.preventDefault();
      event.stopPropagation();
      toggleGroup(items);
    } else browse();
  }

  function switchPanel(event: MouseEvent, mode: 'nearby' | 'places' | 'group') {
    const items = mode === 'nearby' ? panelItems : mode === 'places' ? located : selectedGroup?.items;
    if (items) handleGroupClick(event, items, () => panelMode = mode);
  }

  function selectPhoto(event: MouseEvent, item: LocatedMemory) {
    event.preventDefault();
    event.stopPropagation();
    if (event.shiftKey) {
      const list = galleryItems ?? panelItems.slice(0, 100);
      selectMemoryRange(item.memory.id, list.map(entry => entry.memory));
    } else {
      // Plain click and Ctrl/Cmd-click both preserve the rest of the selection.
      toggleMemorySelection(item.memory.id);
    }
  }
  let shiftHeld = false;
  let hoveredId: string | null = null;

  // A Places row spans all its photos. Nearby and gallery rows each span one.
  $: rangeRows = places.length && !cityGallery
    ? places.map(place => place.memories)
    : (galleryItems ?? panelItems.slice(0, 100)).map(item => [item]);

  function rangeBetween(rows: LocatedMemory[][], anchor: string | null, target: string | null) {
    if (!anchor || !target) return [];
    const start = rows.findIndex(row => row.some(item => item.memory.id === anchor));
    const end = rows.findIndex(row => row[0].memory.id === target);
    return start < 0 || end < 0 ? [] : rows.slice(Math.min(start, end), Math.max(start, end) + 1);
  }

  $: previewRows = shiftHeld ? rangeBetween(rangeRows, $lastSelectedMemoryId, hoveredId) : [];
  $: previewIds = new Set(previewRows.map(row => row[0].memory.id));
  $: previewCount = previewRows.reduce((count, row) => count + row.length, 0);
  $: removing = previewRows.every(row => row.every(item => $selectedMemoryIds.has(item.memory.id)));

  function clickPlace(event: MouseEvent, place: MemoryPlace) {
    if (!event.shiftKey && !event.ctrlKey && !event.metaKey) return choosePlace(place);
    const id = place.memories[0].memory.id;
    const range = event.shiftKey ? rangeBetween(rangeRows, $lastSelectedMemoryId, id) : [];
    toggleGroup(range.length ? range.flat() : place.memories);
    lastSelectedMemoryId.set(id);
  }

  let drawing = false;
  let zoneCount: number | null = null;
  let bearing = 0;
  let pitch = 0;
  let density = true;
  const STRENGTH_STORAGE = 'bereal_map_strengths';
  let densityStrength = 100;
  let groupingStrength = 100;
  const zoneModes = {
    hybrid: ['Hybrid', 'Enclose a marker to select its whole cluster. For partial overlaps, only photos inside the zone count.'],
    overlap: ['Any overlap', 'Touch any part of a cluster marker to select all its photos.'],
    precise: ['Precise', 'Select only photos whose GPS locations fall inside the zone.']
  };
  let zoneMode: keyof typeof zoneModes = 'hybrid';
  let groupingTimer: ReturnType<typeof setTimeout> | undefined;

  function saveStrengths() {
    try {
      localStorage.setItem(STRENGTH_STORAGE, JSON.stringify({ densityStrength, groupingStrength, zoneMode }));
    } catch { /* Map preferences are optional. */ }
  }

  function heatIntensity(): maplibregl.ExpressionSpecification {
    const scale = densityStrength / 100;
    return ['interpolate', ['linear'], ['zoom'], 0, 0.9 * scale, 6, 1.25 * scale, 11, 1.5 * scale];
  }

  function setDensityStrength(value: number) {
    densityStrength = value;
    if (map?.getLayer('memory-heat')) map.setPaintProperty('memory-heat', 'heatmap-intensity', heatIntensity());
    saveStrengths();
  }

  // 100% preserves Studio's original 80-pixel clustering radius.
  function groupingRadius() {
    return Math.round(80 * groupingStrength / 100);
  }

  function setGroupingStrength(value: number) {
    groupingStrength = value;
    saveStrengths();
    clearTimeout(groupingTimer);
    groupingTimer = setTimeout(async () => {
      const source = map?.getSource('memories') as GeoJSONSource | undefined;
      const clusterRadius = groupingRadius();
      if (!source || source.getClusterOptions().clusterRadius === clusterRadius) return;
      selectionRequest++;
      await source.setClusterOptions({ cluster: true, clusterRadius });
      if (map?.getSource('memories') !== source) return;
      // Cluster IDs may be reused with different members after a radius change.
      for (const marker of clusterMarkers.values()) marker.remove();
      clusterMarkers.clear();
      map.triggerRepaint();
    }, 180);
  }
  let labels = true;
  let labelLayers: string[] = [];
  const palettes = [
    { name: 'Ocean', sea: '#121b2b', land: '#10415b' },
    { name: 'Slate', sea: '#101015', land: '#30323e' },
    { name: 'Forest', sea: '#0e1920', land: '#23483e' },
  ];
  let palette = palettes[0];

  function applyAppearance() {
    if (!map) return;
    if (!detailedMap && map.getLayer('sea')) {
      map.setPaintProperty('sea', 'background-color', palette.sea);
      map.setPaintProperty('land', 'fill-color', palette.land);
    }
    for (const id of labelLayers) {
      if (map.getLayer(id)) map.setLayoutProperty(id, 'visibility', labels ? 'visible' : 'none');
    }
    updateDensity();
  }

  function updateDensity() {
    if (map?.getLayer('memory-heat')) {
      map.setLayoutProperty('memory-heat', 'visibility', density && located.length >= 2 ? 'visible' : 'none');
    }
  }

  let keyInput = '';
  let tileError = '';
  let detailedMap = false;
  let mapReady = false;
  let loadStage: 'renderer' | 'world' | 'locations' = 'renderer';
  let mapError = '';
  let startFrame = 0;
  let startTimer: ReturnType<typeof setTimeout> | undefined;
  let loadTimer: ReturnType<typeof setTimeout> | undefined;
  const protocol = 'studio-' + crypto.randomUUID();
  let tiles: AbortController | undefined;
  let manualRequest = false;
  $: if (menu !== 'settings' && manualRequest) detailRequest?.abort();
  let detailRequest: AbortController | undefined;
  let clusterEventsInstalled = false;
  let lastViewportUpdate = 0;
  let viewportFrame = 0;
  let markerFrame = 0;
  let lastMarkerUpdate = 0;
  let resizeObserver: ResizeObserver | undefined;
  let lastFocusedMemoryId: string | null = null;
  type CameraPosition = { longitude: number; latitude: number; zoom: number; bearing: number; pitch: number };
  let camera: CameraPosition | null = null;
  let appliedCamera: CameraPosition | null = null;

  $: if (map && mapReady && camera && camera !== appliedCamera) {
    appliedCamera = camera;
    map.jumpTo({ center: [camera.longitude, camera.latitude], zoom: camera.zoom, bearing: camera.bearing, pitch: camera.pitch });
  }
  $: if (!$mapFocusMemory) lastFocusedMemoryId = null;

  $: if (mapReady && map) {
    renderMarkers(selectedGroup, panelOpen ? panelWidth : 0);
    updateViewport();
  }
  $: located = getLocatedMemories($filteredMemories);
  $: panelItems = $visualQuery ? located : visibleItems;
  let fittedQuery = '';
  $: fitResults = $visualQuery || $explorerFilter.activity;
  $: if (!fitResults) fittedQuery = '';
  $: if (mapReady && fitResults && located.length && !$mapFocusMemory) {
    const queryKey = JSON.stringify($explorerFilter);
    if (queryKey !== fittedQuery) {
      fittedQuery = queryKey;
      fitItems(located);
    }
  }
  $: placeLevel = ($explorerFilter.selectedCountry === 'all' ? 'country' : $explorerFilter.selectedCity === 'all' ? 'city' : 'suburb') as PlaceLevel;
  $: places = panelOpen && panelMode === 'places' ? getMemoryPlaces(located, placeLevel) : [];
  $: cityGallery = panelMode === 'places' && placeLevel === 'suburb' && !places.some(place => place.value);
  $: checkedItems = located.filter(item => $selectedMemoryIds.has(item.memory.id));
  $: if (!checkedItems.length && panelMode === 'checked') panelMode = 'nearby';
  $: galleryItems = panelMode === 'checked' ? checkedItems : cityGallery ? [...located].sort(newestFirst)
    : panelMode === 'group' ? selectedGroup?.items : null;
  $: unmappedCount = $filteredMemories.length - located.length;
  $: if (map && mapReady && located) updateSource();
  $: if (map && mapReady && $mapFocusMemory && $mapFocusMemory.id !== lastFocusedMemoryId) {
    const target = located.find((item) => item.memory.id === $mapFocusMemory?.id);
    if (target) {
      lastFocusedMemoryId = target.memory.id;
      focusMemory(target);
    }
  }

  function makeGroups(items: LocatedMemory[]): Map<string, PointGroup> {
    const groups = new Map<string, PointGroup>();
    for (const item of items) {
      const key = `${item.latitude.toFixed(5)},${item.longitude.toFixed(5)}`;
      const group = groups.get(key);
      if (group) group.items.push(item);
      else groups.set(key, { key, items: [item], latitude: item.latitude, longitude: item.longitude });
    }
    for (const group of groups.values()) group.items.sort(newestFirst);
    return groups;
  }

  function selectedIn(items: LocatedMemory[], ids: Set<string>) {
    return items.reduce((sum, item) => sum + Number(ids.has(item.memory.id)), 0);
  }

  function markSelection(button: HTMLElement, count: number, total: number) {
    const label = button.dataset.baseLabel ?? button.getAttribute('aria-label') ?? '';
    button.dataset.baseLabel = label;
    button.classList.toggle('is-checked', count > 0);
    button.setAttribute('aria-label', count ? `${label}, ${count} of ${total} selected` : label);
    if (button.classList.contains('memory-map-cluster')) {
      button.title = count ? count + ' of ' + total + ' selected · ' + groupHint : groupHint;
      button.classList.toggle('is-partial', count > 0 && count < total);
      button.style.setProperty('--selected-share', (100 * count / total) + '%');
    }
    if (count) button.dataset.checked = count === total ? '✓' : `✓ ${count}/${total}`;
    else delete button.dataset.checked;
  }

  // A cluster's membership is stable until its marker leaves the map or the
  // source changes. Share the worker lookup between the badge and photo gallery.
  const clusterItems = new WeakMap<Marker, Promise<LocatedMemory[]>>();

  async function readCluster(source: GeoJSONSource, id: number, marker: Marker) {
    const groups = groupedPoints;
    const items: LocatedMemory[] = [];
    for (let offset = 0; ; offset += 512) {
      const leaves = await source.getClusterLeaves(id, 512, offset);
      if (clusterMarkers.get(id) !== marker || groups !== groupedPoints) return [];
      for (const leaf of leaves) {
        const group = groups.get(String(leaf.properties?.key));
        if (group) items.push(...group.items);
      }
      if (leaves.length < 512) return items;
    }
  }

  function getClusterItems(source: GeoJSONSource, id: number, marker: Marker) {
    const cached = clusterItems.get(marker);
    if (cached) return cached;
    const pending = readCluster(source, id, marker).catch(error => {
      clusterItems.delete(marker);
      throw error;
    });
    clusterItems.set(marker, pending);
    return pending;
  }

  async function enclosedClusters(stroke: ZonePoint[]) {
    const source = map?.getSource('memories') as GeoJSONSource | undefined;
    if (!map || !source) return [];
    if (zoneMode === 'precise') return [];
    const origin = map.getContainer().getBoundingClientRect();
    const groups: Promise<LocatedMemory[]>[] = [];
    for (const [id, marker] of clusterMarkers) {
      const box = marker.getElement().getBoundingClientRect();
      const center = { x: box.left - origin.left + box.width / 2, y: box.top - origin.top + box.height / 2 };
      if (box.width && zoneMatchesCircle(stroke, center, box.width / 2, zoneMode)) {
        groups.push(getClusterItems(source, id, marker));
      }
    }
    return (await Promise.all(groups)).flat();
  }

  async function updateClusterBadge(id: number, marker: Marker, ids: Set<string>) {
    const button = marker.getElement();
    const total = Number(button.dataset.total);
    if (!ids.size) return markSelection(button, 0, total);
    const source = map?.getSource('memories') as GeoJSONSource | undefined;
    if (!source) return;
    try {
      const items = await getClusterItems(source, id, marker);
      if (clusterMarkers.get(id) === marker && ids === $selectedMemoryIds) {
        markSelection(button, selectedIn(items, ids), total);
      }
    } catch {
      // Clusters can disappear while the worker is regrouping points.
      if (clusterMarkers.get(id) === marker) markSelection(button, 0, total);
    }
  }

  let checkedPoints = new Set<number>();
  function syncSelection(ids: Set<string>) {
    if (!map?.getSource('memories')) return;
    const next = new Set<number>();
    let id = 0;
    for (const group of groupedPoints.values()) {
      const count = ids.size ? selectedIn(group.items, ids) : 0;
      const marker = markers.get(group.key);
      if (marker) markSelection(marker.getElement(), count, group.items.length);
      if (count) next.add(id);
      if (checkedPoints.has(id) !== Boolean(count)) {
        map.setFeatureState({ source: 'memories', id }, { checked: Boolean(count) });
      }
      id++;
    }
    checkedPoints = next;
    for (const [clusterId, marker] of clusterMarkers) void updateClusterBadge(clusterId, marker, ids);
  }

  $: if (map && mapReady) syncSelection($selectedMemoryIds);

  function toFeatureCollection(): GeoJSON.FeatureCollection {
    return {
      type: 'FeatureCollection',
      features: [...groupedPoints.values()].map((group, id) => ({
        type: 'Feature', id,
        geometry: { type: 'Point', coordinates: [group.longitude, group.latitude] },
        properties: { key: group.key, memoryCount: group.items.length },
      })),
    };
  }

  function toHeatFeatureCollection(): GeoJSON.FeatureCollection {
    return {
      type: 'FeatureCollection',
      features: [...groupedPoints.values()].map((group) => ({
        type: 'Feature',
        geometry: { type: 'Point', coordinates: [group.longitude, group.latitude] },
        properties: { memoryCount: group.items.length },
      })),
    };
  }

  function installLayers() {
    if (!map) return;
    map.addSource('memories', {
      type: 'geojson', data: toFeatureCollection(), cluster: true, maxzoom: 20,
      clusterRadius: groupingRadius(), clusterMaxZoom: 19,
      clusterProperties: { memoryTotal: ['+', ['get', 'memoryCount']] },
    });
    checkedPoints.clear();
    syncSelection($selectedMemoryIds);
    map.addSource('memory-heat-data', { type: 'geojson', data: toHeatFeatureCollection() });
    map.addLayer({
      id: 'memory-heat', type: 'heatmap', source: 'memory-heat-data',
      maxzoom: 12,
      paint: {
        'heatmap-weight': ['interpolate', ['linear'], ['get', 'memoryCount'], 1, 0.45, 3, 0.85, 10, 1.5, 50, 2.6, 200, 4],
        'heatmap-intensity': heatIntensity(),
        'heatmap-radius': ['interpolate', ['linear'], ['zoom'], 0, 36, 3, 60, 6, 90, 11, 106],
        'heatmap-opacity': ['interpolate', ['linear'], ['zoom'], 0, 0.65, 6, 0.85, 9, 0.55, 12, 0],
        'heatmap-color': ['interpolate', ['linear'], ['heatmap-density'], 0, 'rgba(19,104,171,0)', 0.18, '#167db4', 0.38, '#20b5d4', 0.62, '#77d9df', 0.82, '#f4dd6d', 1, '#fff2b0'],
      },
    });
    map.addLayer({
      id: 'memory-clusters', type: 'circle', source: 'memories', filter: ['has', 'point_count'],
      paint: {
        'circle-color': '#f5f9ff',
        'circle-radius': ['step', ['get', 'memoryTotal'], 20, 10, 24, 50, 29, 200, 34],
        'circle-stroke-color': '#135477', 'circle-stroke-width': 3,
      },
    });
    map.addLayer({
      id: 'memory-single-hit', type: 'circle', source: 'memories', filter: ['!', ['has', 'point_count']],
      paint: { 'circle-radius': 6, 'circle-color': ['case', ['boolean', ['feature-state', 'checked'], false], '#38bdf8', '#b8e8ff'], 'circle-opacity': 0.9, 'circle-stroke-color': '#102d40', 'circle-stroke-width': 2 },
    });
    labelLayers = detailedMap ? map.getStyle().layers
      .filter(layer => layer.type === 'symbol' && layer.layout?.['text-field'] && layer.layout.visibility !== 'none')
      .map(layer => layer.id) : [];
    applyAppearance();
    if (!clusterEventsInstalled) {
      clusterEventsInstalled = true;
      map.on('click', 'memory-clusters', (event) => {
        if (!map) return;
        const feature = map.queryRenderedFeatures(event.point, { layers: ['memory-clusters'] })[0];
        const clusterId = feature?.properties?.cluster_id;
        if (typeof clusterId !== 'number') return;
        const source = map.getSource('memories') as GeoJSONSource;
        openCluster(source, clusterId, feature.geometry.type === 'Point' ? feature.geometry.coordinates as [number, number] : [0, 0], event.originalEvent);
      });
      map.on('click', 'memory-single-hit', (event) => {
        if (!map) return;
        const feature = map.queryRenderedFeatures(event.point, { layers: ['memory-single-hit'] })[0];
        const group = groupedPoints.get(String(feature?.properties?.key ?? ''));
        if (group) handleGroupClick(event.originalEvent, group.items, () => selectGroup(group));
      });
      map.on('mouseenter', 'memory-single-hit', () => { if (map) map.getCanvas().style.cursor = 'pointer'; });
      map.on('mouseleave', 'memory-single-hit', () => { if (map) map.getCanvas().style.cursor = ''; });
      map.on('mouseenter', 'memory-clusters', () => { if (map) map.getCanvas().style.cursor = 'pointer'; });
      map.on('mouseleave', 'memory-clusters', () => { if (map) map.getCanvas().style.cursor = ''; });
    }
  }

  function updateSource() {
    if (!map || sourceItems === located) return;
    // Closing a context menu can replay the filters with a fresh array of the same photos.
    const previous = sourceItems;
    sourceItems = located;
    if (previous?.length === located.length && located.every((item, index) => {
      const old = previous[index];
      return item.memory === old.memory && item.latitude === old.latitude && item.longitude === old.longitude;
    })) return;
    selectionRequest++;
    groupedPoints = makeGroups(located);
    if (lastFocusedMemoryId && !located.some((item) => item.memory.id === lastFocusedMemoryId)) {
      lastFocusedMemoryId = null;
      mapFocusMemory.set(null);
    }
    const source = map.getSource('memories') as GeoJSONSource | undefined;
    if (source) source.setData(toFeatureCollection());
    const heatSource = map.getSource('memory-heat-data') as GeoJSONSource | undefined;
    if (heatSource) heatSource.setData(toHeatFeatureCollection());
    updateDensity();
    for (const marker of markers.values()) marker.remove();
    markers.clear();
    for (const marker of clusterMarkers.values()) marker.remove();
    clusterMarkers.clear();
    syncSelection($selectedMemoryIds);
    if (selectedGroup) {
      const ids = new Set(located.map((item) => item.memory.id));
      const preferredId = selectedGroup.items[0]?.memory.id;
      const items = groupedPoints.get(selectedGroup.key)?.items.slice()
        ?? selectedGroup.items.filter((item) => ids.has(item.memory.id));
      const preferredIndex = items.findIndex(item => item.memory.id === preferredId);
      if (preferredIndex > 0) items.unshift(...items.splice(preferredIndex, 1));
      selectedGroup = items.length ? { ...selectedGroup, items } : null;
      if (!selectedGroup && panelMode === 'group') panelMode = 'nearby';
    }
    updateViewport();
  }

  function updateViewport() {
    if (!map) return;
    const instance = map;
    const width = usableWidth();
    const height = container.clientHeight;
    const center = instance.getCenter().lng;
    // Rotation and tilt make geographic bounding boxes inaccurate.
    visibleItems = located
      .filter(({ longitude, latitude }) => {
        const wrapped = longitude + 360 * Math.round((center - longitude) / 360);
        const { x, y } = instance.project([wrapped, latitude]);
        return x >= 0 && x <= width && y >= 0 && y <= height;
      })
      .sort((a, b) => b.memory.takenAt.localeCompare(a.memory.takenAt));
  }

  function queueViewportUpdate() {
    if (!mapReady || viewportFrame) return;
    viewportFrame = requestAnimationFrame(() => {
      viewportFrame = 0;
      const now = performance.now();
      if (now - lastViewportUpdate < 85) return;
      lastViewportUpdate = now;
      updateViewport();
    });
  }

  function queueMarkerUpdate() {
    if (!mapReady || markerFrame) return;
    markerFrame = requestAnimationFrame(() => {
      markerFrame = 0;
      const now = performance.now();
      if (now - lastMarkerUpdate < 55) return;
      lastMarkerUpdate = now;
      renderMarkers();
    });
  }

  function addImage(parent: HTMLElement, path: string | undefined, className: string) {
    if (!path) return;
    const image = document.createElement('img');
    image.className = className;
    image.alt = '';
    image.loading = 'lazy';
    image.src = getSafeImageSrc(path);
    image.addEventListener('error', () => {
      if (image.dataset.fallbackAttempted) return;
      image.dataset.fallbackAttempted = 'true';
      getMediaDataUrl(path).then((url) => { if (image.isConnected) image.src = url; }).catch(() => {});
    });
    parent.append(image);
  }

  function createPin(group: PointGroup): HTMLButtonElement {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'memory-map-pin';
    if (group.items.length > 1) button.classList.add('is-group');
    button.setAttribute('aria-label', group.items.length === 1
      ? `Memory from ${group.items[0].memory.dateFormatted}`
      : `${group.items.length} memories at this location`);
    button.title = group.items.length === 1 && $memoryHeaderSettings.showWeekdays
      ? `${memoryWeekday(group.items[0].memory)} · ${group.items[0].memory.dateFormatted}`
      : button.getAttribute('aria-label')!;
    button.title += group.items.length > 1 ? ' · ' + groupHint : ' · Ctrl/⌘-click to toggle photo selection';
    const photo = document.createElement('span');
    photo.className = 'memory-map-pin-photo';
    const first = group.items[0].memory;
    addImage(photo, getMemoryCover(first), 'memory-map-pin-main');
    if (first.secondaryPath && first.secondaryPath !== getMemoryCover(first) && !/\.(mp4|mov|m4v|webm)(\?|$)/i.test(first.secondaryPath)) {
      addImage(photo, first.secondaryPath, 'memory-map-pin-pip');
    }
    button.append(photo);
    if (group.items.length > 1) {
      const badge = document.createElement('span');
      badge.className = 'memory-map-pin-count';
      badge.textContent = String(group.items.length);
      button.append(badge);
    }
    bindMapMenu(button, 'Photos at this location', () => group.items);
    button.addEventListener('click', (event) => {
      event.stopPropagation();
      handleGroupClick(event, group.items, () => selectGroup(group, group.items[0]));
    });
    return button;
  }

  let menuRequest = 0;
  function bindMapMenu(button: HTMLButtonElement, name: string, resolve: () => LocatedMemory[] | Promise<LocatedMemory[]>) {
    button.addEventListener('mousedown', event => {
      if (event.button === 2) event.stopPropagation();
    });
    button.addEventListener('contextmenu', async event => {
      event.preventDefault();
      event.stopPropagation();
      // A cluster lookup can outlive its marker or the user's next click.
      const request = ++menuRequest;
      try {
        const items = await resolve();
        if (!button.isConnected || request !== menuRequest || !items.length) return;
        openContextMenu(event, items.length === 1 ? items[0].memory : {
          name,
          memories: items.map(item => item.memory),
        });
      } catch (error) {
        if (button.isConnected) console.warn('Could not open map photo menu', error);
      }
    });
  }

  function newestFirst(a: LocatedMemory, b: LocatedMemory) {
    return b.memory.takenAt.localeCompare(a.memory.takenAt) || a.memory.id.localeCompare(b.memory.id);
  }

  function selectGroup(group: PointGroup, preferred?: LocatedMemory) {
    selectionRequest++;
    if (preferred?.memory.id !== lastFocusedMemoryId) mapFocusMemory.set(null);
    const items = [...group.items].sort(newestFirst);
    const index = preferred ? items.findIndex(item => item.memory.id === preferred.memory.id) : -1;
    if (index > 0) items.unshift(...items.splice(index, 1));
    selectedGroup = { ...group, items };
    visibleGroupCount = 40;
    panelOpen = true;
    panelMode = 'group';
    if (panelScroll) panelScroll.scrollTop = 0;
  }

  async function openCluster(source: GeoJSONSource, id: number, coordinates: [number, number], event: MouseEvent) {
    const instance = map;
    if (!instance) return;
    if (event.ctrlKey || event.metaKey) {
      const marker = clusterMarkers.get(id);
      if (!marker) return;
      try {
        const items = await getClusterItems(source, id, marker);
        if (clusterMarkers.get(id) === marker) toggleGroup(items);
      } catch (error) {
        if (clusterMarkers.get(id) === marker) console.warn('Could not select map cluster', error);
      }
      return;
    }
    const request = ++selectionRequest;
    const stale = () => request !== selectionRequest || map !== instance || instance.getSource('memories') !== source;
    try {
      const zoom = await source.getClusterExpansionZoom(id);
      if (stale()) return;
      const marker = clusterMarkers.get(id);
      if (!marker) return;
      const items = await getClusterItems(source, id, marker);
      if (stale() || !items.length) return;
      selectGroup({ key: 'cluster-' + id, items, longitude: coordinates[0], latitude: coordinates[1] });
      instance.easeTo({
        center: coordinates, zoom: Math.max(instance.getZoom(), Math.min(zoom, MAP_MAX_ZOOM)),
        offset: [mapPanelOffset(), 0], duration: 240,
      });
    } catch (error) {
      if (!stale()) console.warn('Could not open map cluster', error);
    }
  }

  function usableWidth() {
    return container.clientWidth - (panelOpen ? panelWidth + 16 : 0);
  }

  function mapPanelOffset(): number {
    return panelOpen ? -(panelWidth + 16) / 2 : 0;
  }

  function renderMarkers(selection = selectedGroup, reservedWidth = panelOpen ? panelWidth : 0) {
    if (!map || !map.getLayer('memory-single-hit')) return;
    const canvas = map.getCanvas();
    const clusters = map.queryRenderedFeatures([[0, 0], [canvas.clientWidth, canvas.clientHeight]], { layers: ['memory-clusters'] });
    const center = map.getCenter().lng;
    const wrap = (lng: number) => lng + 360 * Math.round((center - lng) / 360);
    const obstacles: MapObstacle[] = [];
    const clusterIds = new Set<number>();
    for (const feature of clusters) {
      const id = feature.properties?.cluster_id;
      if (typeof id !== 'number' || feature.geometry.type !== 'Point') continue;
      if (clusterIds.has(id)) continue;
      clusterIds.add(id);
      const count = Number(feature.properties?.memoryTotal ?? feature.properties?.point_count ?? 0);
      const size = count >= 200 ? 64 : count >= 50 ? 56 : count >= 10 ? 48 : 42;
      const coordinates = feature.geometry.coordinates as [number, number];
      const point = map.project([wrap(coordinates[0]), coordinates[1]]);
      obstacles.push({ x: point.x, y: point.y, radius: size / 2 + 6 });
      const previous = clusterMarkers.get(id);
      const signature = [count, ...coordinates].join(',');
      if (previous?.getElement().dataset.signature === signature) continue;
      previous?.remove();
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'memory-map-cluster';
      button.dataset.signature = signature;
      button.textContent = count >= 1000 ? `${(count / 1000).toFixed(count < 10000 ? 1 : 0)}k` : String(count);
      button.style.setProperty('--cluster-size', size + 'px');
      button.setAttribute('aria-label', `Explore ${count} memories in this area`);
      button.dataset.total = String(count);
      button.title = groupHint;
      button.addEventListener('click', (event) => {
        event.stopPropagation();
        const source = map?.getSource('memories') as GeoJSONSource | undefined;
        if (source) openCluster(source, id, coordinates, event);
      });
      const marker = new maplibregl.Marker({ element: button, anchor: 'center' }).setLngLat(coordinates).addTo(map);
      clusterMarkers.set(id, marker);
      bindMapMenu(button, 'Photos in this area', () => {
        const source = map?.getSource('memories') as GeoJSONSource | undefined;
        return source ? getClusterItems(source, id, marker) : [];
      });
      void updateClusterBadge(id, marker, $selectedMemoryIds);
    }
    for (const [id, marker] of clusterMarkers) {
      if (!clusterIds.has(id)) { marker.remove(); clusterMarkers.delete(id); }
    }
    const features = map.queryRenderedFeatures([[0, 0], [canvas.clientWidth, canvas.clientHeight]], { layers: ['memory-single-hit'] });
    const keys = new Set(features.map(feature => String(feature.properties?.key ?? '')));
    if (selection && groupedPoints.has(selection.key)) keys.add(selection.key);
    const candidates: PinCandidate[] = [];
    for (const key of keys) {
      const group = groupedPoints.get(key);
      if (!group) continue;
      const {x, y} = map.project([wrap(group.longitude), group.latitude]);
      const selected = selection?.key === key;
      const cover = (selected ? selection : group)!.items[0].memory;
      candidates.push({key, x, y, count: group.items.length, selected, takenAt: cover.takenAt, hasPhoto: !!getMemoryCover(cover)});
    }
    // Controls float over the map. Crossing one must not reposition the photo.
    const previous = new Map<string, number>();
    for (const [key, marker] of markers) previous.set(key, Number(marker.getElement().dataset.offset));
    const layout = layoutMapPins(candidates, obstacles, canvas.clientWidth - reservedWidth, canvas.clientHeight, previous);
    for (const [key, marker] of markers) {
      const element = marker.getElement();
      const selected = selection?.key === key;
      if (layout.get(key) !== Number(element.dataset.offset) || selected !== element.classList.contains('is-focused')
        || (selected && element.dataset.cover !== selection?.items[0].memory.id)) {
        marker.remove();
        markers.delete(key);
      }
    }
    for (const [key, offset] of layout) {
      if (markers.has(key)) continue;
      const group = selection?.key === key ? selection : groupedPoints.get(key);
      if (!group) continue;
      const element = createPin(group);
      element.dataset.offset = String(offset);
      element.dataset.cover = group.items[0].memory.id;
      element.classList.toggle('is-below', offset > 0);
      if (group === selection) {
        element.classList.add('is-focused');
        element.setAttribute('aria-label', 'Selected memory from ' + group.items[0].memory.dateFormatted + ' · ' + element.title);
      }
      markSelection(element, selectedIn(group.items, $selectedMemoryIds), group.items.length);
      const marker = new maplibregl.Marker({ element, anchor: offset > 0 ? 'top' : 'bottom', offset: [0, offset] })
        .setLngLat([group.longitude, group.latitude]).addTo(map);
      markers.set(key, marker);
    }
  }

  function fitItems(items: LocatedMemory[]) {
    if (!map || !items.length) return;
    if (items.length === 1) {
      map.easeTo({ center: [items[0].longitude, items[0].latitude], zoom: detailedMap ? 8.5 : 4.5, offset: [mapPanelOffset(), 0], duration: 300 });
      return;
    }
    const longitudes = items.map((item) => (item.longitude + 360) % 360).sort((a, b) => a - b);
    let gapIndex = 0;
    let largestGap = -1;
    for (let i = 0; i < longitudes.length; i++) {
      const next = i === longitudes.length - 1 ? longitudes[0] + 360 : longitudes[i + 1];
      const gap = next - longitudes[i];
      if (gap > largestGap) { largestGap = gap; gapIndex = i; }
    }
    let west = longitudes[(gapIndex + 1) % longitudes.length];
    let east = longitudes[gapIndex] + (gapIndex === longitudes.length - 1 ? 0 : 360);
    if (east < west) east += 360;
    if (west > 180) { west -= 360; east -= 360; }
    const south = Math.min(...items.map((item) => item.latitude));
    const north = Math.max(...items.map((item) => item.latitude));
    if (west === east && south === north) {
      map.easeTo({ center: [items[0].longitude, items[0].latitude], zoom: detailedMap ? 8.5 : 4.5, offset: [mapPanelOffset(), 0], duration: 300 });
      return;
    }
    map.fitBounds([[west, south], [east, north]], {
      padding: { top: 72, bottom: 72, left: 72, right: panelOpen ? panelWidth + 36 : 72 },
      maxZoom: detailedMap ? 10 : 4.5,
      duration: 350,
    });
  }

  function focusMemory(item: LocatedMemory) {
    if (!map) return;
    const group = groupedPoints.get(`${item.latitude.toFixed(5)},${item.longitude.toFixed(5)}`);
    if (group) selectGroup(group, item);
    map.easeTo({ center: [item.longitude, item.latitude], zoom: Math.max(map.getZoom(), MEMORY_FOCUS_ZOOM), offset: [mapPanelOffset(), 0], duration: 700 });
  }

  function clearPlaceTo(level: 'country' | 'city' | 'suburb') {
    explorerFilter.update((filter) => ({ ...filter,
      selectedCountry: level === 'country' ? 'all' : filter.selectedCountry,
      selectedCity: level === 'suburb' ? filter.selectedCity : 'all',
      selectedSuburb: 'all',
    }));
  }

  function choosePlace(place: { name: string; value: string | null; memories: LocatedMemory[] }) {
    visibleGroupCount = 40;
    if (panelScroll) panelScroll.scrollTop = 0;
    fitItems(place.memories);
    if (!place.value || placeLevel === 'suburb') {
      if (place.value) explorerFilter.update((filter) => ({ ...filter, selectedSuburb: place.value! }));
      selectGroup({ key: `place-${placeLevel}-${place.name}`, items: place.memories, latitude: place.memories[0].latitude, longitude: place.memories[0].longitude });
      return;
    }
    explorerFilter.update((filter) => ({ ...filter,
      selectedCountry: placeLevel === 'country' ? place.value! : filter.selectedCountry,
      selectedCity: placeLevel === 'city' ? place.value! : 'all',
      selectedSuburb: 'all',
    }));
  }

  async function enableDetail(manual = false) {
    if (!map) return;
    const instance = map;
    const key = keyInput.trim();
    if (!key) { tileError = 'Enter a MapTiler API key to load detailed tiles.'; return; }
    tileError = '';
    const styleUrl = `https://api.maptiler.com/maps/streets-v4-dark/style.json?key=${encodeURIComponent(key)}`;
    detailRequest?.abort();
    const request = new AbortController();
    detailRequest = request;
    manualRequest = manual;
    try {
      const style = await fetchResource(styleUrl, 'json', request.signal);
      if (style?.version !== 8 || !style.sources || !Array.isArray(style.layers)) throw new Error('Invalid style');
      if (request.signal.aborted || map !== instance) return;
      localStorage.setItem(KEY_STORAGE, key);
      localStorage.setItem(DETAIL_STORAGE, 'true');
      instance.setMaxZoom(MAP_MAX_ZOOM);
      tiles?.abort();
      tiles = new AbortController();
      detailedMap = true;
      instance.setStyle(style, { diff: false });
      if (menu === 'settings') menu = null;
    } catch (error) {
      if (request.signal.aborted || map !== instance) return;
      if (detailedMap) useOfflineMap(false);
      tileError = error instanceof Error && /^HTTP 40[13]$/.test(error.message)
        ? 'Check your MapTiler key and usage limits.' : 'Details unavailable. Check your connection and retry.';
      if (manual) menu = 'settings';
    } finally {
      if (detailRequest === request) detailRequest = undefined;
    }
  }

  function useOfflineMap(savePreference = true) {
    if (!map) return;
    detailRequest?.abort();
    tiles?.abort();
    detailedMap = false;
    map.setStyle(OFFLINE_STYLE, { diff: false });
    map.setMaxZoom(MAP_MAX_ZOOM);
    if (savePreference) localStorage.setItem(DETAIL_STORAGE, 'false');
    if (menu === 'settings') menu = null;
  }

  function disposeMap() {
    menu = null;
    clearTimeout(groupingTimer);
    drawing = false;
    zoneCount = null;
    cancelAnimationFrame(startFrame);
    cancelAnimationFrame(viewportFrame);
    cancelAnimationFrame(markerFrame);
    startFrame = viewportFrame = markerFrame = 0;
    clearTimeout(startTimer);
    clearTimeout(loadTimer);
    detailRequest?.abort();
    tiles?.abort();
    maplibregl.removeProtocol(protocol);
    resizeObserver?.disconnect();
    resizeObserver = undefined;
    for (const marker of markers.values()) marker.remove();
    markers.clear();
    for (const marker of clusterMarkers.values()) marker.remove();
    clusterMarkers.clear();
    lastFocusedMemoryId = null;
    const instance = map;
    map = null;
    mapReady = false;
    clusterEventsInstalled = false;
    sourceItems = undefined;
    instance?.remove();
    container?.replaceChildren();
  }

  function failMap(message: string) {
    mapError = message;
    disposeMap();
  }

  function initializeMap() {
    loadStage = 'world';
    let instance: maplibregl.Map;
    try {
      maplibregl.setWorkerUrl(mapWorkerUrl);
      // MapLibre workers forward custom protocols to the owning map.
      maplibregl.addProtocol(protocol, async ({ url, type }, controller) => {
        const lifetime = tiles?.signal;
        if (!lifetime || lifetime.aborted) throw new DOMException('Cancelled', 'AbortError');
        const cancel = () => controller.abort();
        lifetime.addEventListener('abort', cancel, { once: true });
        try {
          const data = await fetchResource(url.replace(protocol + ':', 'https:'), type, controller.signal);
          return { data };
        } finally {
          lifetime.removeEventListener('abort', cancel);
        }
      });
      instance = new maplibregl.Map({
        transformRequest: url => ({
          url: url.startsWith('https://') && !url.startsWith(location.origin + '/')
            ? protocol + url.slice(5) : url,
        }),
        container, style: OFFLINE_STYLE,
        center: camera ? [camera.longitude, camera.latitude] : [0, 24],
        zoom: camera?.zoom ?? 1.7, minZoom: 1, maxZoom: MAP_MAX_ZOOM,
        bearing: camera?.bearing ?? 0, pitch: camera?.pitch ?? 0,
        // Use consistent degrees per pixel above and below the canvas midpoint.
        aroundCenter: false, rotateSpeed: 0.24, pitchSpeed: -0.15, maxPitch: 60,
        attributionControl: false,
      });
    } catch {
      failMap('The graphics renderer could not start. You can retry the map or browse your memories.');
      return;
    }
    map = instance;
    appliedCamera = camera;
    loadTimer = setTimeout(() => {
      if (map === instance && !mapReady) failMap('The offline map did not finish loading. Retry to start it again.');
    }, 15_000);

    instance.on('error', (event) => {
      if (detailedMap) {
        const failed = tiles;
        queueMicrotask(() => {
          if (map !== instance || !detailedMap || tiles !== failed) return;
          useOfflineMap(false);
          tileError = 'Detailed tiles unavailable. Retry when connected.';
        });
        return;
      }
      const sourceId = 'sourceId' in event ? event.sourceId : undefined;
      if (!mapReady || sourceId === 'countries' || sourceId === 'memories' || sourceId === 'memory-heat-data') {
        queueMicrotask(() => {
          if (map === instance) failMap('The map could not load its local geography or memory locations.');
        });
      }
    });
    instance.on('webglcontextlost', () => queueMicrotask(() => {
      if (map === instance) failMap('The graphics renderer was interrupted. Retry to reopen the map.');
    }));
    instance.scrollZoom.setZoomRate(1 / 80);
    instance.scrollZoom.setWheelZoomRate(1 / 300);
    instance.addControl(new maplibregl.AttributionControl({ compact: true }), 'bottom-left');
    const syncAngles = () => {
      bearing = Math.round(instance.getBearing());
      pitch = Math.round(instance.getPitch());
    };
    syncAngles();
    instance.on('rotate', syncAngles);
    instance.on('pitch', syncAngles);
    instance.on('sourcedata', (event) => {
      if (!mapReady && event.sourceId === 'countries' && event.isSourceLoaded) loadStage = 'locations';
    });
    instance.on('style.load', () => {
      for (const marker of markers.values()) marker.remove();
      markers.clear();
      for (const marker of clusterMarkers.values()) marker.remove();
      clusterMarkers.clear();
      groupedPoints = makeGroups(located);
      sourceItems = located;
      try { installLayers(); }
      catch {
        queueMicrotask(() => {
          if (map === instance) failMap('The map could not prepare the memory locations.');
        });
      }
    });
    instance.on('move', queueViewportUpdate);
    instance.on('moveend', () => {
      if (!mapReady) return;
      updateViewport();
      const center = instance.getCenter();
      camera = { longitude: center.lng, latitude: center.lat, zoom: instance.getZoom(), bearing: instance.getBearing(), pitch: instance.getPitch() };
      appliedCamera = camera;
    });
    instance.on('render', queueMarkerUpdate);
    instance.on('idle', () => {
      if (!instance.getLayer('memory-single-hit')) return;
      if (!mapReady) {
        clearTimeout(loadTimer);
        mapReady = true;
        updateViewport();
        if (!$mapFocusMemory && !camera) fitItems(located);
        // Make the offline map usable before requesting any optional detailed tiles.
        try {
          if (keyInput && localStorage.getItem(DETAIL_STORAGE) === 'true') void enableDetail();
        } catch {}
      }
      renderMarkers();
    });
    resizeObserver = new ResizeObserver(() => {
      if (container.clientWidth && container.clientHeight) instance.resize();
    });
    resizeObserver.observe(container);
  }

  function startMap() {
    mapError = '';
    detailedMap = false;
    loadStage = 'renderer';
    // Paint the loading state before allocating the WebGL context.
    startFrame = requestAnimationFrame(() => {
      startFrame = 0;
      startTimer = setTimeout(initializeMap, 0);
    });
  }

  onMount(() => {
    try {
      const saved = JSON.parse(localStorage.getItem(STRENGTH_STORAGE) ?? '{}');
      if (['hybrid', 'overlap', 'precise'].includes(saved.zoneMode)) zoneMode = saved.zoneMode;
      if (Number.isInteger(saved.densityStrength) && saved.densityStrength >= 25 && saved.densityStrength <= 200) densityStrength = saved.densityStrength;
      if (Number.isInteger(saved.groupingStrength) && saved.groupingStrength >= 50 && saved.groupingStrength <= 200) groupingStrength = saved.groupingStrength;
    } catch { /* Keep defaults for missing or invalid preferences. */ }
    try { keyInput = localStorage.getItem(KEY_STORAGE) || import.meta.env.VITE_MAPTILER_KEY || ''; } catch {}
    // Memories stays mounted behind other workflows. Release the renderer
    // and its tile requests while hidden, preserving the camera and selection.
    return currentView.subscribe(view => {
      if (view === 'memories') startMap();
      else disposeMap();
    });
  });

  onDestroy(disposeMap);
</script>

<svelte:window on:pointerdown|capture={event => { menuRequest++; dismissMenu(event); }}
  on:keydown={event => { if (event.key === 'Escape') menuRequest++; shiftHeld = event.shiftKey; }}
  on:keyup={event => shiftHeld = event.shiftKey}
  on:blur={() => { shiftHeld = false; hoveredId = null; }} />

{#snippet rangeLabel(id: string)}
  {#if hoveredId === id && previewIds.has(id) && previewCount > 1}
    <span class="range-label">{removing ? '− Deselect' : '+ Select'} {previewCount} photos</span>
  {/if}
{/snippet}

{#snippet groupCount(items: LocatedMemory[])}
  {@const checked = selectedIn(items, $selectedMemoryIds)}
  <button type="button" class="group-count" disabled={!items.length}
    title={checked === items.length ? 'Deselect this group' : 'Select this group'}
    aria-pressed={checked === items.length && checked > 0 ? true : checked ? 'mixed' : false}
    on:click={() => toggleGroup(items)}>
    {items.length} {items.length === 1 ? 'memory' : 'memories'}
    {#if checked}<Check size={12} /> {checked} selected{/if}
  </button>
{/snippet}

{#snippet photoCheck(item: LocatedMemory)}
  {@const checked = $selectedMemoryIds.has(item.memory.id)}
  {#if selecting}
    <button type="button" class="photo-check" aria-pressed={checked} title={checked ? 'Deselect photo' : 'Select photo'}
      aria-label={`${checked ? 'Deselect' : 'Select'} photo from ${item.memory.dateFormatted}`}
      on:click={(event) => selectPhoto(event, item)}>
      {#if checked}<Check size={15} strokeWidth={3} />{/if}
    </button>
  {:else if checked}
    <span class="photo-check selected-mark" aria-label="Selected"><Check size={15} strokeWidth={3} /></span>
  {/if}
{/snippet}

{#snippet resetControl(label: string, disabled: boolean, reset: () => void)}
  <button type="button" class="reset-control" aria-label={`Reset ${label}`} title={`Reset ${label}`} {disabled} on:click={reset}>
    <RotateCcw size={14} />
  </button>
{/snippet}

<NavigationState record={false} name="map-zone" bind:value={drawing} initial={false} layer={true} />
<NavigationState record={false} name="map-settings" bind:value={menu} initial={null} layer={true} />
<NavigationState name="map-panel" bind:value={panelOpen} initial={true} layer={false} />
<NavigationState group="map-panel" name="map-panel-mode" bind:value={panelMode} initial={'nearby'} layer={false} />
<NavigationState group="map-panel" name="map-group" bind:value={selectedGroup} initial={null} layer={false} />
<NavigationState name="map-camera" bind:value={camera} initial={null} layer={false} record={false} />

<div class="memories-map-shell" class:panel-collapsed={!panelOpen} class:drawing class:has-selection={$selectedMemoryIds.size > 0}>
  <div class="map-canvas" bind:this={container} inert={!mapReady} aria-label="Interactive map of geotagged memories"></div>

  {#if !mapReady}
    <div class="map-status-overlay">
      {#if mapError}
        <MapLoadStatus title="Map unavailable" detail={mapError} onRetry={startMap}
          onBrowse={() => activeExplorerView.set('grid')} />
      {:else}
        <MapLoadStatus
          title={loadStage === 'renderer' ? 'Starting the map' : loadStage === 'world' ? 'Loading the offline world map' : 'Placing your memories'}
          detail={loadStage === 'renderer' ? 'Preparing the graphics renderer.' : loadStage === 'world' ? 'Loading country outlines from your device.' : `Preparing ${located.length.toLocaleString()} geotagged ${located.length === 1 ? 'memory' : 'memories'} for the map.`}
          onBrowse={() => activeExplorerView.set('grid')} />
      {/if}
    </div>
  {:else}
  {#if map}
    <MapZone {map} {enclosedClusters} items={located} bind:drawing bind:count={zoneCount} />
  {/if}
  <div class="map-topline">
    <span><MapPin size={14} /> {located.length} mapped</span>
    {#if unmappedCount > 0}<span class="muted">{unmappedCount} without location</span>{/if}
  </div>

  <div class="map-actions">
    <button type="button" class="draw-zone" aria-pressed={drawing} disabled={!located.length}
      title={drawing ? 'Cancel drawing (Esc)' : 'Draw around photo locations to select them'}
      on:click={() => { menu = null; drawing = !drawing; }}>
      {#if drawing}<X size={16} /> Cancel{:else}<Lasso size={16} /> {zoneCount ? 'Redraw' : 'Draw zone'}{/if}
    </button>
    <button type="button" on:click={() => fitItems(located)} disabled={!located.length} title="Fit all filtered memories"><Scan size={17} /> Fit results</button>
    <button type="button" data-map-menu aria-label="Map settings" aria-expanded={menu === 'settings'} on:click={() => toggleMenu('settings')} title="Map detail settings"><Layers size={17} /> {detailedMap ? 'Detailed map' : tileError ? 'Offline map · Retry' : 'Offline map'}</button>
  </div>

  <div class="camera-tools">
    <button type="button" aria-label="Zoom in" title="Zoom in" on:click={() => map?.zoomIn()}><Plus size={16} /></button>
    <button type="button" aria-label="Zoom out" title="Zoom out" on:click={() => map?.zoomOut()}><Minus size={16} /></button>
    <div class="compass-tools">
      <button type="button" class:changed={bearing || pitch} aria-label="Reset rotation and tilt"
        title="Reset rotation and tilt · North up, flat" on:click={() => map?.resetNorthPitch({ duration: 320 })}>
        <span style:transform={`perspective(100px) rotateX(${pitch}deg) rotate(${-bearing}deg)`}><Navigation size={17} fill="currentColor" /></span>
      </button>
      <button type="button" data-map-menu aria-expanded={menu === 'camera'} aria-label="Rotation and tilt"
        title="Adjust rotation and tilt" on:click={() => toggleMenu('camera')}><ChevronRight size={14} /></button>
    </div>
    <button type="button" data-map-menu aria-expanded={menu === 'layers'} aria-label="Photo layers"
      title="Density, photo clustering and draw zone" on:click={() => toggleMenu('layers')}><SlidersHorizontal size={17} /></button>
  </div>

  {#if menu}
    {#key menu}
      <div class="map-tile-settings" role="group" aria-labelledby="map-tool-title">
        <button type="button" class="close-button" on:click={() => menu = null} aria-label="Close map settings"><X size={16} /></button>
        {#if menu === 'camera'}
          <h3 id="map-tool-title">Rotation and tilt</h3>
          <div class="camera-heading">
            <div class="compass" role="slider" tabindex="0" aria-label="Compass bearing" aria-valuenow={bearing}
              aria-valuemin={-180} aria-valuemax={180} aria-valuetext={`${bearing}°`}
              on:pointerdown={turnCompass} on:pointermove={turnCompass}
              on:keydown={(event) => {
                if (event.key === 'Home') map?.setBearing(0);
                else if (event.key === 'ArrowLeft' || event.key === 'ArrowDown') map?.setBearing(bearing - 1);
                else if (event.key === 'ArrowRight' || event.key === 'ArrowUp') map?.setBearing(bearing + 1);
                else return;
                event.preventDefault();
              }}>
              <span style:transform={`perspective(100px) rotateX(${pitch}deg) rotate(${-bearing}deg)`}><b>N</b><Navigation size={21} fill="currentColor" /></span>
            </div>
            <p>Drag the needle to rotate the map. Click the toolbar compass to face north and level the view.</p>
          </div>
          <div class="adjustment">
            <Slider label="Rotation" unit="°" min={-180} max={180} bind:value={() => bearing, value => map?.setBearing(value)} />
            {@render resetControl('rotation', !bearing, () => map?.setBearing(0))}
          </div>
          <div class="adjustment">
            <Slider label="Tilt" unit="°" max={60} bind:value={() => pitch, value => map?.setPitch(value)} />
            {@render resetControl('tilt', !pitch, () => map?.setPitch(0))}
          </div>
        {:else if menu === 'layers'}
          <h3 id="map-tool-title">Photo layers</h3>
          <Toggle label="Memory density" checked={density} onChange={value => { density = value; updateDensity(); }} />
          <div class="adjustment">
            <Slider label="Density strength" unit="%" min={25} max={200} step={5} disabled={!density}
              bind:value={() => densityStrength, setDensityStrength} />
            {@render resetControl('density strength', densityStrength === 100, () => setDensityStrength(100))}
          </div>
          <div class="adjustment">
            <Slider label="Photo clustering" unit="%" min={50} max={200} step={5}
              bind:value={() => groupingStrength, setGroupingStrength} />
            {@render resetControl('photo clustering', groupingStrength === 100, () => setGroupingStrength(100))}
          </div>
          <p>Lower values show more pins. Higher values group photos farther apart.</p>
          <strong class="zone-label">Draw zone</strong>
          <div class="zone-modes" role="group" aria-label="Draw zone selection">
            {#each Object.keys(zoneModes) as key}
              {@const mode = key as keyof typeof zoneModes}
              <button type="button" aria-pressed={zoneMode === mode}
                on:click={() => { zoneMode = mode; saveStrengths(); }}>{zoneModes[mode][0]}</button>
            {/each}
          </div>
          <p>{zoneModes[zoneMode][1]}</p>
        {:else}
          <h3 id="map-tool-title">Map settings</h3>
          {#if detailedMap}
            <Toggle label="Map labels" checked={labels} onChange={value => { labels = value; applyAppearance(); }} disabled={!labelLayers.length} />
          {:else}
            <div class="palettes">
              {#each palettes as option}
                <button type="button" aria-pressed={palette === option} on:click={() => { palette = option; applyAppearance(); }}>
                  <span style:background={`linear-gradient(145deg, ${option.sea} 45%, ${option.land} 46%)`}></span>{option.name}
                </button>
              {/each}
            </div>
          {/if}
          <h3>Map detail</h3>
          <p>The included world map works offline. A MapTiler key adds streets and place labels. MapTiler sees the viewed area and your IP address. Photos and pins stay on this device.</p>
          <label for="maptiler-key">MapTiler API key</label>
          <input id="maptiler-key" type="password" bind:value={keyInput} placeholder="Paste your key" autocomplete="off" />
          {#if tileError}<p class="tile-error" role="alert">{tileError}</p>{/if}
          <div class="settings-buttons">
            <button type="button" on:click={() => enableDetail(true)}>Use detailed map</button>
            <button type="button" on:click={() => useOfflineMap()}>Use offline map</button>
          </div>
          <a href="https://cloud.maptiler.com/account/keys/" target="_blank" rel="noopener noreferrer">Get or manage a MapTiler key</a>
        {/if}
      </div>
    {/key}
  {/if}

  {#if !detailedMap}<div class="offline-label">Offline world overview · Natural Earth</div>{/if}
  {#if density && located.length >= 2}
    <div class="density-legend" class:with-offline-label={!detailedMap} aria-label="Memory density: blue means fewer photos, yellow means more photos">
      <strong>Memory density</strong><span class="density-scale" aria-hidden="true"></span><span>Fewer</span><span>More</span>
    </div>
  {/if}

  {#if !located.length}
    <div class="map-empty"><MapPin size={28} /><h3>No mapped memories</h3><p>{unmappedCount ? 'These memories have no GPS coordinates. Try another filter or browse them in Memories and Calendar.' : 'No memories match the current filters.'}</p></div>
  {/if}

  <aside bind:clientWidth={panelWidth} class:collapsed={!panelOpen} class:group-open={panelMode === 'group'} class="map-results">
    <div class="panel-header">
      <div>
        <strong>{$visualQuery ? 'Search results' : 'Explore places'}</strong>
        {#if checkedItems.length && panelOpen}
          <button type="button" class="checked-list" aria-pressed={panelMode === 'checked'}
            title="Show selected photos in the current map filters"
            on:click={() => { panelMode = panelMode === 'checked' ? 'nearby' : 'checked'; panelScroll.scrollTop = 0; }}>
            <Check size={13} /> {checkedItems.length} selected
          </button>
        {:else}
          <span>{panelItems.length} {$visualQuery ? 'mapped' : 'in view'}</span>
        {/if}
      </div>
      {#if panelOpen}
        <button type="button" class="select-mode" aria-pressed={selecting}
          title={selecting ? 'Return to browsing and keep selected photos' : 'Select photos · Shift-click for a range'}
          on:click={() => selecting = !selecting}>
          {#if selecting}<Check size={14} /> Done{:else}<SquareCheck size={14} /> Select{/if}
        </button>
      {/if}
      <button type="button" on:click={() => (panelOpen = !panelOpen)} aria-label={panelOpen ? 'Collapse results panel' : 'Expand results panel'}><ChevronRight size={18} /></button>
    </div>
    {#if panelOpen}
      <div class="panel-tabs">
        <button type="button" class:active={panelMode === 'nearby'} title={groupHint} on:click={event => switchPanel(event, 'nearby')}>{$visualQuery ? 'Matches' : 'In this area'}</button>
        <button type="button" class:active={panelMode === 'places'} title="Ctrl/⌘-click to toggle all filtered map photos" on:click={event => switchPanel(event, 'places')}>Places</button>
        {#if selectedGroup}<button type="button" class:active={panelMode === 'group'} title={groupHint} on:click={event => switchPanel(event, 'group')}>Photos ({selectedGroup.items.length})</button>{/if}
      </div>
      <div bind:this={panelScroll} class="panel-scroll" data-navigation-scroll="map-results">
        {#if panelMode === 'nearby'}
          {#if panelItems.length === 0}<p class="panel-empty">{$visualQuery ? 'No matching memories have a mapped location.' : 'Move the map to an area with memories.'}</p>{/if}
          {#each panelItems.slice(0, 100) as item (item.memory.id)}
            <div role="group" class="photo-choice" class:checked={$selectedMemoryIds.has(item.memory.id)}
                class:is-range-preview={previewIds.has(item.memory.id) && !removing}
                class:is-range-deselect-preview={previewIds.has(item.memory.id) && removing}
                on:pointerenter={() => hoveredId = item.memory.id} on:pointerleave={() => hoveredId = null}>
              {@render rangeLabel(item.memory.id)}
              <button type="button" class="result-row" on:contextmenu={(event) => openContextMenu(event, item.memory)} on:click={(event) => isSelectionClick(event) ? selectPhoto(event, item) : focusMemory(item)}
                aria-pressed={selecting ? $selectedMemoryIds.has(item.memory.id) : undefined}
                on:dblclick={(event) => { if (!isSelectionClick(event)) openFeedAt(item.memory); }}
                title={selecting ? 'Click to toggle · Shift-click for a range' : 'Show on map · Ctrl/⌘-click to select · Shift-click for a range'}>
                <span class="row-thumbnail"><MemoryMapThumbnail memory={item.memory} /></span>
                <span><strong title={$memoryHeaderSettings.showWeekdays ? memoryWeekday(item.memory) : undefined}>{item.memory.dateFormatted}</strong><small>{item.memory.city || item.memory.locationName || 'Location recorded'}</small>{#if item.memory.caption}<span class="caption" title={item.memory.caption}>{item.memory.caption}</span>{/if}</span>
                <MapPin size={15} />
              </button>
              {@render photoCheck(item)}
            </div>
          {/each}
          {#if panelItems.length > 100}<small class="more-count">Showing 100 of {panelItems.length} {$visualQuery ? 'mapped matches' : 'in view'}</small>{/if}
        {:else if panelMode === 'places'}
          <div class="place-breadcrumbs">
            <button type="button" on:click={() => clearPlaceTo('country')}>Countries</button>
            {#if $explorerFilter.selectedCountry !== 'all'}<ChevronRight size={13} /><button type="button" on:click={() => clearPlaceTo('city')}>{$explorerFilter.selectedCountry}</button>{/if}
            {#if $explorerFilter.selectedCity !== 'all'}<ChevronRight size={13} /><button type="button" on:click={() => clearPlaceTo('suburb')}>{$explorerFilter.selectedCity}</button>{/if}
          </div>
          {#if !cityGallery}
            <p class="place-hint">{placeLevel === 'country' ? 'Countries' : placeLevel === 'city' ? 'Cities' : 'Neighbourhoods and suburbs'} · {places.length}</p>
            {#each places as place (place.name)}
              {@const checked = selectedIn(place.memories, $selectedMemoryIds)}
              {@const id = place.memories[0].memory.id}
              <button type="button" class="place-row" title={place.name + ' · ' + groupHint + ' · Shift-click for a range'}
                class:is-range-preview={previewIds.has(id) && !removing}
                class:is-range-deselect-preview={previewIds.has(id) && removing}
                on:pointerenter={() => hoveredId = id} on:pointerleave={() => hoveredId = null}
                aria-pressed={checked === place.count ? true : checked ? 'mixed' : false}
                on:contextmenu={(event) => openContextMenu(event, { name: place.name, memories: place.memories.map(item => item.memory) })}
                on:click={event => clickPlace(event, place)}>
                {@render rangeLabel(id)}
                <span class="row-thumbnail"><MemoryMapThumbnail memory={place.memories[0].memory} /></span>
                <span class="place-name">{place.name}
                  {#if checked}<small><Check size={12} /> {checked} selected</small>{/if}
                </span>
                <strong>{place.count}</strong><ChevronRight size={14} />
              </button>
            {/each}
          {:else}
            <div class="place-hint">{@render groupCount(located)}</div>
          {/if}
        {:else if panelMode === 'group' && selectedGroup}
          <div class="selected-head">
            {@render groupCount(selectedGroup.items)}
            <button type="button" on:click={() => { selectionRequest++; mapFocusMemory.set(null); selectedGroup = null; panelMode = 'nearby'; }} aria-label="Clear selection"><X size={15} /></button>
          </div>
        {/if}
        {#if galleryItems}
          <div class="group-gallery">
            {#each galleryItems.slice(0, visibleGroupCount) as item (item.memory.id)}
              <div role="group" class="photo-choice" class:checked={$selectedMemoryIds.has(item.memory.id)}
                class:is-range-preview={previewIds.has(item.memory.id) && !removing}
                class:is-range-deselect-preview={previewIds.has(item.memory.id) && removing}
                on:pointerenter={() => hoveredId = item.memory.id} on:pointerleave={() => hoveredId = null}>
                {@render rangeLabel(item.memory.id)}
                <button type="button" class="gallery-card" on:contextmenu={(event) => openContextMenu(event, item.memory)} on:click={(event) => isSelectionClick(event) ? selectPhoto(event, item) : openFeedAt(item.memory)}
                  title={selecting ? 'Click to toggle · Shift-click for a range' : 'Open memory · Ctrl/⌘-click to select · Shift-click for a range'}
                  aria-pressed={selecting ? $selectedMemoryIds.has(item.memory.id) : undefined}
                  aria-label={`${selecting ? 'Toggle selection' : 'Open memory'} from ${item.memory.dateFormatted}`}>
                  <span class="gallery-thumbnail"><MemoryMapThumbnail memory={item.memory} /></span>
                  <span><strong title={$memoryHeaderSettings.showWeekdays ? memoryWeekday(item.memory) : undefined}>{item.memory.dateFormatted}</strong><small>{item.memory.city || item.memory.locationName || 'Location recorded'}</small>{#if item.memory.caption}<span class="caption" title={item.memory.caption}>{item.memory.caption}</span>{/if}</span>
                </button>
                {@render photoCheck(item)}
              </div>
            {/each}
          </div>
          {#if galleryItems.length > visibleGroupCount}<button type="button" class="show-more" on:click={() => (visibleGroupCount += 40)}>Show more ({galleryItems.length - visibleGroupCount} remaining)</button>{/if}
        {/if}
      </div>
    {/if}
  </aside>
  {/if}
</div>

<style>
  .memories-map-shell { flex: 1; min-height: 0; position: relative; overflow: hidden; border-radius: 14px; background: #121b2b; color: #f7f9fc; }
  .map-canvas { isolation: isolate; position: absolute; inset: 0; }
  .map-status-overlay { position: absolute; inset: 0; z-index: 5; display: flex; }
  .map-topline, .map-actions, .offline-label { position: absolute; z-index: 3; }
  .map-topline { left: 16px; top: 16px; display: flex; gap: 10px; align-items: center; padding: 9px 12px; border-radius: 10px; font-size: 12px; font-weight: 650; }
  .map-topline span { display: inline-flex; align-items: center; gap: 5px; }
  .muted { color: var(--text-secondary); font-weight: 500; }
  .map-actions { left: 16px; top: 62px; display: flex; gap: 8px; }
  .map-actions button, .settings-buttons button { border: 0; border-radius: 9px; background: #f7f9fc; color: #162537; padding: 8px 10px; display: inline-flex; gap: 6px; align-items: center; font-size: 12px; font-weight: 700; cursor: pointer; }
  .map-actions button:disabled { opacity: .55; cursor: not-allowed; }
  .settings-buttons button:hover { filter: brightness(.9); }
  .offline-label { bottom: max(42px, var(--credit-inset)); left: 16px; color: var(--text-secondary); font-size: var(--type-caption); border-radius: 6px; padding: 5px 7px; }
  .density-legend { position: absolute; z-index: 3; left: 16px; bottom: calc(var(--credit-inset) + 42px); display: grid; grid-template-columns: 1fr 1fr; column-gap: 9px; align-items: center; width: 148px; padding: 8px 10px; border-radius: 8px; color: var(--text-secondary); font-size: 9px; }
  .density-legend.with-offline-label { bottom: calc(max(42px, var(--credit-inset)) + 30px); }
  .density-legend strong { grid-column: 1 / -1; color: #f2f8fc; font-size: var(--type-caption); margin-bottom: 6px; }
  .density-scale { grid-column: 1 / -1; height: 7px; border-radius: 99px; background: linear-gradient(90deg, #167db4, #20b5d4, #77d9df, #f4dd6d, #fff2b0); margin-bottom: 4px; }
  .density-legend span:last-child { text-align: right; }
  .map-results { position: absolute; z-index: 3; right: 16px; top: 16px; bottom: 16px; width: var(--map-panel-width, clamp(300px, 36%, 420px)); display: flex; flex-direction: column; border-radius: var(--radius-lg); overflow: hidden; }
  .map-results.group-open:not(.collapsed) { width: clamp(300px, 38%, 440px); }
  .map-results.collapsed { bottom: auto; width: max-content; min-width: 190px; }
  .panel-header { display: flex; flex: none; gap: 12px; align-items: center; justify-content: space-between; padding: 14px; }
  .panel-header div { display: flex; flex-direction: column; gap: 3px; }
  .panel-header strong { font-size: 14px; }
  .panel-header span { color: var(--text-secondary); font-size: 11px; }
  .panel-header button { display:grid; place-items:center; flex:none; border-radius:7px; background:#ffffff0d; }
  .panel-header button:hover { background:#ffffff20; }
  .panel-header button, .selected-head button, .close-button { color: #d6e6ef; background: transparent; border: 0; cursor: pointer; padding: 4px; }
  .collapsed .panel-header button { transform: rotate(180deg); }
  .panel-tabs { display: flex; padding: 4px; gap: 5px; margin: 0 12px 10px; border-radius: var(--radius-md); background: var(--bg-input); }
  .panel-tabs button { flex: 1; border: 0; border-radius: 7px; padding: 7px; background: transparent; font-weight: 600; color: var(--text-secondary); font-size: 11px; cursor: pointer; }
  .panel-tabs button.active { background: var(--border-medium); color: var(--text-main); }
  .panel-scroll {
    min-height:0; overflow:auto; overscroll-behavior:contain; scrollbar-gutter:stable;
    padding:0 9px 10px 12px; margin-right:5px;
  }
  .panel-scroll::-webkit-scrollbar { width:11px; }
  .panel-scroll::-webkit-scrollbar-track { background:var(--border-medium); border-radius:10px; }
  .panel-scroll::-webkit-scrollbar-thumb { background:var(--text-muted); border:2px solid var(--border-medium); border-radius:10px; min-height:42px; }
  .panel-scroll::-webkit-scrollbar-thumb:hover { background:#e3f5ff; }
  @supports not selector(::-webkit-scrollbar) {
    .panel-scroll { scrollbar-color:var(--text-muted) var(--border-medium); }
  }
  .result-row, .place-row { width: 100%; display: flex; align-items: center; gap: 13px; border: 0; border-radius: 9px; padding: 8px; background: transparent; color: #f1f7fb; text-align: left; cursor: pointer; }
  .row-thumbnail { display: block; width: 94px; aspect-ratio: 3 / 4; flex: none; overflow: hidden; border-radius: 8px; background: var(--bg-input); --map-thumbnail-pip-border: 2.5px; --map-thumbnail-pip-radius: 9px; }
  .result-row > span:not(.row-thumbnail) { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 3px; }
  .result-row strong { font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .result-row small { font-size: 11px; color: var(--text-secondary); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .panel-scroll :is(.is-range-preview, .is-range-deselect-preview) {
    --range-color: #7dd3fc;
    outline: 2px solid var(--range-color);
    outline-offset: -2px;
  }
  .panel-scroll .is-range-deselect-preview { --range-color: #fda4af; }
  .range-label {
    position: absolute; z-index: 2; bottom: 6px; left: 50%; transform: translateX(-50%);
    background: var(--range-color); color: var(--text-inverse); pointer-events: none;
    border-radius: var(--radius-full); padding: 3px 7px; font-size: 11px; font-weight: 700; white-space: nowrap;
  }
  .place-row { position:relative; justify-content: space-between; padding: 11px 9px; font-size: 12px; }
  .place-row strong { color: var(--accent-yellow); }
  .place-row[aria-pressed=true] { background:color-mix(in srgb, var(--status-info) 10%, transparent); }
  .place-row[aria-pressed=true] .row-thumbnail { outline:2px solid var(--status-info); outline-offset:-2px; }
  .place-row .place-name { min-width: 0; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .place-breadcrumbs { display: flex; align-items: center; gap: 2px; flex-wrap: wrap; padding: 4px 8px 0; color: #9ecce5; }
  .place-breadcrumbs button { border: 0; background: transparent; color: var(--accent-yellow); cursor: pointer; padding: 5px 2px; font-size: 11px; }
  .place-hint { margin: 5px 9px; color: var(--text-secondary); font-size: 11px; }
  .panel-scroll .group-count {
    display:inline-flex; align-items:center; gap:5px; padding:4px 7px; border:1px solid var(--border-medium);
    border-radius:var(--radius-sm); background:var(--bg-input); color:var(--text-secondary); cursor:pointer;
  }
  .panel-scroll .group-count:hover, .panel-scroll .group-count:not([aria-pressed=false]) { color:var(--status-info); border-color:var(--status-info); }
  .selected-head { display: flex; align-items: center; justify-content: space-between; padding: 7px 9px; font-size: 11px; color: var(--accent-yellow); }
  .group-gallery { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; padding: 4px 0; }
  .gallery-card { display: flex; flex-direction: column; overflow: hidden; padding: 0; border: 1px solid var(--border-medium); border-radius: 9px; color: #eef8ff; background: var(--bg-input); text-align: left; cursor: pointer; }
  .gallery-card:hover { border-color: var(--accent-yellow); background: #25465c; }
  .gallery-thumbnail { display: block; width: 100%; aspect-ratio: 3 / 4; overflow: hidden; background: var(--bg-input); }
  .gallery-card > span:last-child { display: flex; flex-direction: column; gap: 4px; padding: 9px; min-width: 0; width:100%; }
  .gallery-card strong, .gallery-card small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .gallery-card strong { font-size: 12px; font-weight:650; }
  .gallery-card small { font-size: 11px; color: var(--text-secondary); }
  .show-more { display: block; width: calc(100% - 14px); margin: 8px 7px; border: 1px solid var(--border-medium); border-radius: 8px; padding: 9px; background: var(--bg-input); color: #d9f1ff; font-size: 11px; cursor: pointer; }
  .more-count, .panel-empty { display: block; padding: 12px; font-size: 11px; color: var(--text-secondary); }
  .map-tile-settings { position: absolute; z-index: 5; padding: 16px; border-radius: 12px; }
  .map-tile-settings h3 { font-size: 15px; margin: 0 0 8px; }
  .map-tile-settings p { font-size: 11px; line-height: 1.5; color: var(--text-secondary); margin: 0 0 10px; }
  .map-tile-settings label { display: block; font-size: 11px; margin-bottom: 5px; }
  .map-tile-settings input { width: 100%; border: 1px solid var(--border-medium); background: var(--bg-input); border-radius: 7px; color: white; padding: 8px; }
  .map-tile-settings .tile-error { color: #ffbdbd; margin-top: 8px; }
  .settings-buttons { display: flex; gap: 7px; margin: 11px 0; }
  .settings-buttons button { font-size: var(--type-caption); }
  .map-tile-settings a { color: var(--accent-yellow); font-size: 11px; }
  .close-button { position: absolute; right: 9px; top: 9px; }
  .map-empty { position: absolute; z-index: 2; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(300px, 60%); text-align: center; padding: 25px; border-radius: 12px; background: var(--bg-card); }
  .map-empty h3 { margin: 8px 0; font-size: 16px; }
  .map-empty p { margin: 0; color: var(--text-secondary); font-size: 12px; line-height: 1.5; }
  :global(.memory-map-pin) { display: block; position: absolute; box-sizing: border-box; width: 96px; height: 128px; padding: 0; border: 3px solid white; border-radius: 12px; background: #22435b; box-shadow: 0 4px 14px #06111ec0; cursor: pointer; }
  :global(.memory-map-pin.is-focused) { z-index: 2; border-color: var(--accent-yellow); box-shadow: 0 8px 22px #06111ed9, 0 0 0 4px rgba(255,230,0,.25); }
  :global(.memory-map-pin.is-focused::after) { background: var(--accent-yellow); }
  :global(.memory-map-pin::after) { content: ''; position: absolute; left: calc(50% - 10px); bottom: -13px; width: 20px; height: 13px; background: white; clip-path: polygon(0 0, 100% 0, 50% 100%); }
  :global(.memory-map-pin.is-below::after) { top: -13px; bottom: auto; transform: rotate(180deg); }
  :global(.memory-map-pin-photo) { position: absolute; inset: 0; overflow: hidden; border-radius: 8px; }
  :global(.memory-map-pin-main) { display: block; width: 100%; height: 100%; object-fit: cover; }
  :global(.memory-map-pin-pip) { position: absolute; left: 4%; top: 4%; width: 40%; aspect-ratio: 3 / 4; border: 2px solid white; border-radius: 6px; object-fit: cover; box-shadow: 0 2px 7px #06111eb8; }
  :global(.memory-map-pin-count) { position: absolute; z-index: 1; right: 8px; top: 8px; min-width: 24px; height: 24px; display: grid; place-items: center; border: 2px solid #fff; border-radius: 99px; background: #ffe66b; color: #13293b; font-size: 11px; font-weight: 850; padding: 0 5px; box-shadow: 0 2px 8px #06111eb0; }
  :global(.memory-map-cluster) { width: var(--cluster-size, 42px); height: var(--cluster-size, 42px); display: grid; place-items: center; padding: 0; border: 3px solid #c2efff; border-radius: 50%; background: #f5f9ff; color: #112338; font-size: 13px; font-weight: 850; font-variant-numeric: tabular-nums; cursor: pointer; box-shadow: 0 4px 14px #06111ec9, 0 0 0 5px #d8f4ff45; }
  /* Shift alone can make the last pointer-clicked button match :focus-visible. */
  :global(html[data-focus-modality="keyboard"] .memory-map-pin:focus-visible),
  :global(html[data-focus-modality="keyboard"]) button:focus-visible,
  input:focus-visible, a:focus-visible { outline: 2px solid var(--accent-yellow); outline-offset: 3px; }
  :global(.maplibregl-control-container) { color: #173247; }
  .camera-tools, .map-topline, .map-actions, .map-results, .density-legend, .offline-label, .map-tile-settings {
    background: color-mix(in srgb, var(--bg-card) 96%, transparent);
    color: var(--text-main);
    border: 1px solid var(--border-medium);
    box-shadow: 0 6px 22px #0003;
  }
  .camera-tools, .map-actions { display:flex; padding:4px; gap:3px; border-radius:var(--radius-md); }
  .camera-tools { position:absolute; top:116px; left:16px; flex-direction:column; z-index:3; }
  .camera-tools button { display:grid; place-items:center; height:32px; border-radius:7px; cursor:pointer; }
  .compass-tools { display:grid; grid-template-columns:32px 22px; background:var(--bg-input); border-radius:7px; }
  .compass-tools span { display:grid; }
  .compass-tools button:first-child { border-radius:7px 0 0 7px; }
  .compass-tools button:last-child { border-radius:0 7px 7px 0; border-left:1px solid var(--border-medium); color:var(--text-secondary); }
  .camera-tools .changed, .camera-tools button[aria-expanded=true], .map-actions button[aria-expanded=true] { color:var(--accent-yellow); }
  .map-actions button { background:transparent; color:var(--text-main); }
  .camera-tools button:hover, .map-actions button:hover:not(:disabled), .panel-tabs button:hover, .result-row:hover, .place-row:hover, .gallery-card:hover { background:var(--border-subtle); }

  .place-row strong { border-radius:99px; padding:3px 8px; background:var(--border-subtle); font-variant-numeric:tabular-nums; }
  .place-row .row-thumbnail { width:54px; --map-thumbnail-pip-radius:4px; --map-thumbnail-pip-border:1px; }


  .place-breadcrumbs button { max-width:100%; overflow:hidden; white-space:nowrap; text-overflow:ellipsis; }
  .caption { display:-webkit-box; line-clamp:2; -webkit-line-clamp:2; -webkit-box-orient:vertical; overflow:hidden; overflow-wrap:anywhere; font-size:12px; margin-top:3px; }
  .map-tile-settings { top:116px; left:var(--map-tool-left); max-height:calc(100% - 130px); overflow:auto; overscroll-behavior:contain; background:var(--bg-card); width:min(334px, calc(100% - var(--map-tool-left) - 16px)); }
  .camera-tools button[aria-expanded=true] { background:var(--border-subtle); }
  .zone-label { font-size:var(--type-support); color:var(--text-main); }
  .zone-modes { display:flex; padding:3px; gap:2px; background:var(--bg-main); border:1px solid var(--border-medium); border-radius:9px; }
  .zone-modes button { flex:1 0 auto; padding:7px 4px; font:inherit; font-size:var(--type-support); font-weight:600; border:0; border-radius:6px; background:transparent; color:var(--text-main); cursor:pointer; }
  .zone-modes button:hover { background:var(--border-medium); }
  .zone-modes button[aria-pressed=true] { background:var(--status-info); color:var(--text-inverse); }
  .zone-modes button:focus-visible { outline:2px solid var(--status-info); }
  .adjustment { display:grid; grid-template-columns:minmax(0, 1fr) 28px; gap:12px; align-items:center; }
  .reset-control { display:grid; place-items:center; width:28px; height:28px; background:var(--bg-input); border:1px solid var(--border-medium); color:var(--text-main); border-radius:var(--radius-sm); cursor:pointer; }
  .reset-control:disabled { color:var(--text-muted); opacity:.5; cursor:default; }
  .reset-control:not(:disabled):hover { background:var(--border-subtle); color:var(--accent-yellow); }
  .camera-heading { display:flex; align-items:center; gap:16px; margin:12px 0 6px; }
  .camera-heading p { margin-bottom:6px; }
  .compass { flex:none; width:76px; height:76px; padding:6px; touch-action:none; user-select:none; cursor:grab; border:1px solid var(--border-medium); border-radius:50%; background:repeating-conic-gradient(var(--text-muted) 0deg 1deg, transparent 1deg 15deg); }
  .compass:focus-visible { outline:2px solid var(--accent-yellow); outline-offset:2px; }
  .compass:active { cursor:grabbing; }
  .compass span { display:grid; place-items:center; position:relative; width:100%; height:100%; border-radius:50%; background:var(--bg-input); color:var(--accent-yellow); pointer-events:none; }
  .compass b { position:absolute; top:3px; font-size:10px; }
  .map-tile-settings :global(.slider-group) { margin:12px 0; }
  .map-tile-settings h3:not(:first-of-type) { border-top:1px solid var(--border-subtle); margin-top:14px; padding-top:14px; }
  .palettes { display:flex; gap:6px; margin-top:10px; }
  .palettes button { flex:1; padding:4px; border:1px solid var(--border-medium); border-radius:8px; font-size:11px; cursor:pointer; }
  .palettes button[aria-pressed=true] { border-color:var(--accent-yellow); }
  .palettes span { display:block; height:24px; border-radius:5px; margin-bottom:4px; }
  .settings-buttons button:first-child { background:var(--accent-yellow); }
  .map-empty { left:calc((100% - clamp(300px, 36%, 420px)) / 2); max-width:42%; }
  .panel-collapsed .map-empty { left:50%; }
  /* Keep the credits and legend anchored even when the selection dock appears. */
  .memories-map-shell { container-type:size; }
  @media (max-width:900px) {
    @container (height < 465px) { .density-legend { display:none; } }
  }
  .memories-map-shell :global(.maplibregl-ctrl-bottom-left) { bottom:var(--credit-inset); }
  .has-selection .map-results:not(.collapsed) { bottom:var(--dock-space); }
  .has-selection .map-tile-settings { max-height:calc(100% - 116px - var(--dock-space)); }
  .drawing .map-actions { z-index:5; pointer-events:none; }
  .drawing .map-actions .draw-zone { pointer-events:auto; background:var(--status-info); color:var(--text-inverse); }
  .drawing .map-results, .drawing .camera-tools { opacity:.55; }
  .panel-header .checked-list, .place-name small { display:flex; align-items:center; gap:4px; font-size:var(--type-caption); color:var(--status-info); font-weight:650; }
  .panel-header .checked-list { align-self:flex-start; padding:1px 5px; background:#38bdf81a; }
  .panel-header .select-mode { display:flex; gap:5px; margin-left:auto; font-size:var(--type-support); font-weight:600; padding:6px 9px; border:1px solid var(--border-medium); background:var(--bg-input); color:var(--text-main); }
  .panel-header .select-mode:hover { background:var(--border-subtle); }
  .panel-header .select-mode[aria-pressed=true] { color:var(--text-inverse); background:var(--status-info); border-color:transparent; }
  .panel-header .checked-list[aria-pressed=true] { background:var(--status-info); color:var(--text-inverse); }
  .photo-choice { position:relative; min-width:0; border-radius:9px; }
  .photo-choice.checked { background:#38bdf819; }
  .photo-choice.checked :is(.row-thumbnail,.gallery-card) { outline:2px solid var(--status-info); outline-offset:-2px; }
  .gallery-card { width:100%; height:100%; }
  .photo-check { position:absolute; top:14px; left:78px; display:grid; place-items:center; width:20px; height:20px; border:1.5px solid white; border-radius:50%; background:#09090b99; color:var(--text-inverse); cursor:pointer; box-shadow:0 1px 5px #0009; }
  .group-gallery .photo-check { left:auto; top:8px; right:8px; width:23px; height:23px; }
  .selected-mark { pointer-events:none; }
  .photo-check:hover, .photo-check.selected-mark, .photo-check[aria-pressed=true] { background:var(--status-info); }
  :global(.memory-map-pin.is-checked:not(.is-focused)), :global(.memory-map-cluster.is-checked) { border-color:var(--status-info); box-shadow:0 0 0 4px #38bdf844, 0 4px 14px #0009; }
  :global(.memory-map-pin.is-checked:not(.is-focused)::after) { background:var(--status-info); }
  :global(.memory-map-cluster.is-checked.is-partial) {
    border: 4px solid transparent;
    background: linear-gradient(#092336, #092336) padding-box,
      conic-gradient(var(--status-info) var(--selected-share), #486175 0) border-box;
  }
  :global(.memory-map-cluster.is-checked) { background:#092336; color:white; }
  :global(.memory-map-pin.is-checked::before), :global(.memory-map-cluster.is-checked:not(.is-partial)::before) {
    content:attr(data-checked); position:absolute; z-index:2; top:-10px; right:-10px; min-width:22px; height:22px;
    display:grid; place-items:center; padding:0 4px; border-radius:99px; border:2px solid var(--bg-card);
    font:800 11px var(--font-ui); background:var(--status-info); color:var(--text-inverse); white-space:nowrap;
  }
  :global(.memory-map-pin.is-checked .memory-map-pin-count) { top:auto; bottom:6px; }
  .memories-map-shell:has(.map-tile-settings) :is(.density-legend, .offline-label) { visibility:hidden; }
  @container (height < 455px) { .density-legend { left:var(--map-tool-left); } }
  @container (height < 415px) { .density-legend { display:none; } }
  @container (width < 670px) {
    .map-results:not(.collapsed), .map-results.group-open:not(.collapsed) { width:46%; }
    .map-actions { flex-wrap:wrap; max-width:48%; }
    .map-actions button { padding:6px; }
    .photo-choice .result-row + .photo-check { left:42px; }
    .map-tile-settings { top:155px; max-height:calc(100% - 168px); }
    .has-selection .map-tile-settings { max-height:calc(100% - 155px - var(--dock-space)); }
    .panel-header { flex-wrap:wrap; gap:4px; }
    .camera-tools { top:155px; }
    .map-topline { flex-wrap:wrap; max-width:46%; padding:5px; }
    .map-topline .muted { display:none; }
    .result-row .row-thumbnail { width:58px; }
    .group-gallery { grid-template-columns:1fr; }
  }
</style>
