<script lang="ts">
  import Skeleton from './Skeleton.svelte';
  import NavigationState from '$components/NavigationState.svelte';
  import type { MonthCount } from '$lib/types';
  import Calendar from 'lucide-svelte/icons/calendar';
  import Activity from 'lucide-svelte/icons/activity';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import { pickerPopover } from '$lib/pickerPopover';

  import ChevronLeft from 'lucide-svelte/icons/chevron-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import ChevronUp from 'lucide-svelte/icons/chevron-up';
  import X from 'lucide-svelte/icons/circle-x';
  import Check from 'lucide-svelte/icons/circle-check';

  let monthTrigger: HTMLButtonElement;
  let calendarTrigger: HTMLButtonElement;

  export let histogram: MonthCount[] = [];
  export let minDate: string = '';
  export let maxDate: string = '';
  export let startDate: string = '';
  export let endDate: string = '';
  export let totalCount: number = 0;
  export let selectedCount: number = 0;
  export let accentColor: 'yellow' | 'purple' = 'yellow';
  export let title: string = 'Date range and timeline';
  export let loading = false;
  export let reserveTimeline = false;
  export let activity = false;

  $: isPurple = accentColor === 'purple';
  $: activeColor = isPurple ? '#c4b5fd' : '#ffe600';
  $: activeGradient0 = isPurple ? '#c4b5fd' : '#ffe600';
  $: activeGradient1 = isPurple ? '#a855f7' : '#f59e0b';
  $: activeGradient2 = isPurple ? '#7e22ce' : '#d97706';
  $: activeBoxFill = isPurple ? 'rgba(168, 85, 247, 0.09)' : 'rgba(255, 230, 0, 0.07)';
  $: activeBoxStroke = isPurple ? 'rgba(168, 85, 247, 0.35)' : 'rgba(255, 230, 0, 0.2)';

  // ─── SVG Coordinate System & Dimensions ──────────────────────────────────────
  let measuredWidth = 0;
  const SVG_H = 130;
  const PAD_X = 36;
  const PAD_TOP = 20;
  const PAD_BOTTOM = 34;
  $: svgWidth = Math.max(1, measuredWidth);
  $: chartWidth = Math.max(0, svgWidth - PAD_X * 2);
  const CHART_H = SVG_H - PAD_TOP - PAD_BOTTOM;

  $: maxCount = Math.max(...histogram.map((h) => h.count), 1);
  $: normalizedMinDate = minDate ? minDate.slice(0, 10) : '';
  $: normalizedMaxDate = maxDate ? maxDate.slice(0, 10) : '';

  const MS_PER_DAY = 86_400_000;

  function monthEnd(month: string): string {
    const [year, number] = month.split('-').map(Number);
    return new Date(Date.UTC(year, number, 0)).toISOString().slice(0, 10);
  }

  function clipRange(start: string, end: string, min: string, max: string): [string, string] {
    return [min && start < min ? min : start, max && end > max ? max : end];
  }

  // Precise day-level memory count calculator that dynamically updates with slider dragging
  function computeSelectedCount(
    hist: MonthCount[],
    start: string,
    end: string,
    total: number,
    minD: string,
    maxD: string
  ): number {
    if (!start && !end) return total;
    if (minD && maxD && start <= minD && end >= maxD) return total;
    if (hist.length === 0) return total;

    const sTime = Date.parse(start || minD || `${hist[0].month}-01`);
    const eTime = Date.parse(end || maxD || monthEnd(hist[hist.length - 1].month));

    if (isNaN(sTime) || isNaN(eTime) || sTime > eTime) {
      return total;
    }

    let calculated = 0;

    for (const h of hist) {
      const [first, last] = clipRange(`${h.month}-01`, monthEnd(h.month), minD, maxD);
      const mStart = Date.parse(first);
      const mEnd = Date.parse(last);
      if (mEnd < mStart) continue;

      // Check overlap
      if (eTime < mStart || sTime > mEnd) {
        // Month completely outside range
        continue;
      }

      if (sTime <= mStart && eTime >= mEnd) {
        // Month completely inside range
        calculated += h.count;
        continue;
      }

      // Month partially overlaps
      const overlapStart = Math.max(sTime, mStart);
      const overlapEnd = Math.min(eTime, mEnd);

      const overlapDays = (overlapEnd - overlapStart) / MS_PER_DAY + 1;
      const totalDays = (mEnd - mStart) / MS_PER_DAY + 1;
      const fraction = Math.min(1, overlapDays / totalDays);
      calculated += Math.round(fraction * h.count);
    }

    return Math.max(0, Math.min(calculated, total));
  }

  // Reactively calculate selected entries count from histogram with continuous day-level precision
  $: selectedCount = computeSelectedCount(
    histogram,
    startDate,
    endDate,
    totalCount,
    normalizedMinDate,
    normalizedMaxDate
  );

  // ─── Smooth Curve Math (Monotone Spline / Catmull-Rom) ───────────────────────

  interface Point {
    x: number;
    y: number;
    count: number;
    month: string;
    label: string;
    isFirstOfYear: boolean;
    first: string;
    last: string;
  }

  const MONTH_NAMES = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const FULL_MONTH_NAMES = [
    'January', 'February', 'March', 'April', 'May', 'June',
    'July', 'August', 'September', 'October', 'November', 'December'
  ];

  function formatMonthShort(mStr: string): string {
    const parts = mStr.split('-');
    if (parts.length < 2) return mStr;
    const mIdx = parseInt(parts[1], 10) - 1;
    const yr = parts[0].slice(2);
    return `${MONTH_NAMES[mIdx]} '${yr}`;
  }

  function formatMonthFull(mStr: string): string {
    const parts = mStr.split('-');
    if (parts.length < 2) return mStr;
    const mIdx = parseInt(parts[1], 10) - 1;
    const yr = parts[0];
    return `${FULL_MONTH_NAMES[mIdx]} ${yr}`;
  }

  function formatDisplayDate(dateStr?: string): string {
    if (!dateStr) return '';
    try {
      const [y, m, d] = dateStr.split('-').map((v) => parseInt(v, 10));
      if (!y || !m || !d) return dateStr;
      return `${d} ${MONTH_NAMES[m - 1]} ${y}`;
    } catch {
      return dateStr;
    }
  }

  $: domainStart = normalizedMinDate || (histogram.length ? `${histogram[0].month}-01` : '');
  $: domainEnd = normalizedMaxDate || (histogram.length ? monthEnd(histogram[histogram.length - 1].month) : '');
  $: firstTime = Date.parse(domainStart);
  $: lastTime = Date.parse(domainEnd);

  $: points = histogram.flatMap((h) => {
    const [first, last] = clipRange(`${h.month}-01`, monthEnd(h.month), domainStart, domainEnd);
    if (last < first) return [];
    const x = timeToX((Date.parse(first) + Date.parse(last)) / 2, firstTime, lastTime, chartWidth);
    const normalized = Math.max(h.count / maxCount, 0.04);
    const y = SVG_H - PAD_BOTTOM - normalized * CHART_H;
    return [{
      x,
      y,
      count: h.count,
      month: h.month,
      label: formatMonthShort(h.month),
      isFirstOfYear: h.month.endsWith('-01'),
      first,
      last,
    }];
  });

  // Generate smooth cubic bezier SVG path from points
  function buildSmoothPath(pts: Point[]): { pathStr: string; areaStr: string } {
    if (pts.length === 0) return { pathStr: '', areaStr: '' };
    if (pts.length === 1) {
      const p = pts[0];
      const pathStr = `M ${p.x - 20} ${p.y} L ${p.x + 20} ${p.y}`;
      const areaStr = `M ${p.x - 20} ${p.y} L ${p.x + 20} ${p.y} L ${p.x + 20} ${SVG_H - PAD_BOTTOM} L ${p.x - 20} ${SVG_H - PAD_BOTTOM} Z`;
      return { pathStr, areaStr };
    }

    let d = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[i === 0 ? 0 : i - 1];
      const p1 = pts[i];
      const p2 = pts[i + 1];
      const p3 = pts[i + 2 >= pts.length ? pts.length - 1 : i + 2];

      const cp1x = p1.x + (p2.x - p0.x) / 6;
      const cp1y = p1.y + (p2.y - p0.y) / 6;
      const cp2x = p2.x - (p3.x - p1.x) / 6;
      const cp2y = p2.y - (p3.y - p1.y) / 6;

      d += ` C ${cp1x.toFixed(1)} ${cp1y.toFixed(1)}, ${cp2x.toFixed(1)} ${cp2y.toFixed(1)}, ${p2.x.toFixed(1)} ${p2.y.toFixed(1)}`;
    }

    const baselineY = SVG_H - PAD_BOTTOM;
    const areaStr = `${d} L ${pts[pts.length - 1].x.toFixed(1)} ${baselineY} L ${pts[0].x.toFixed(1)} ${baselineY} Z`;
    return { pathStr: d, areaStr };
  }

  $: curvePaths = buildSmoothPath(points);

  function getLabelIndices(plotPoints: Point[]): Set<number> {
    if (plotPoints.length === 0) return new Set();
    const last = plotPoints.length - 1;
    const selected = new Set([0, last]);
    const minSpacing = 52;

    function addIfSpaced(index: number) {
      if ([...selected].every((other) => Math.abs(plotPoints[index].x - plotPoints[other].x) >= minSpacing)) {
        selected.add(index);
      }
    }

    plotPoints.forEach((point, index) => {
      if (point.isFirstOfYear) addIfSpaced(index);
    });
    plotPoints.forEach((_, index) => {
      if (plotPoints.length < 18 || index % 3 === 0) addIfSpaced(index);
    });
    return selected;
  }

  $: labelIndices = getLabelIndices(points);

  // ─── Date / Coordinate Conversion Helpers ─────────────────────────────────────

  function timeToX(time: number, min: number, max: number, width: number): number {
    if (!Number.isFinite(time) || !Number.isFinite(min) || !Number.isFinite(max)) return PAD_X;
    const ratio = max === min ? 0.5 : Math.max(0, Math.min(1, (time - min) / (max - min)));
    return PAD_X + ratio * width;
  }

  function xToDate(x: number): string {
    if (!domainStart || !domainEnd) return '';
    const ratio = Math.max(0, Math.min(1, (x - PAD_X) / (chartWidth || 1)));

    const days = Math.round(ratio * (lastTime - firstTime) / MS_PER_DAY);
    return formatDate(new Date(firstTime + days * MS_PER_DAY));
  }

  function formatDate(d: Date): string {
    return d.toISOString().slice(0, 10);
  }

  // Active selection box coordinates
  $: selStartX = startDate ? timeToX(Date.parse(startDate), firstTime, lastTime, chartWidth) : PAD_X;
  $: selEndX = endDate ? timeToX(Date.parse(endDate), firstTime, lastTime, chartWidth) : PAD_X + chartWidth;
  $: boxLeft = Math.min(selStartX, selEndX);
  $: boxRight = Math.max(selStartX, selEndX);
  $: boxWidth = Math.max(boxRight - boxLeft, 2);

  // ─── Click & Drag Selection State ───────────────────────────────────────────

  type DragMode = 'new' | 'left-handle' | 'right-handle' | 'pan';

  let svgElement: SVGSVGElement | null = null;
  let isDragging = false;
  let dragAnchorX: number | null = null;
  let dragMode: DragMode = 'new';
  let hoveredPoint: Point | null = null;
  let cursorSvgX = 0;
  let cursorSvgY = 0;

  function getTimelinePoint(e: MouseEvent): DOMPoint {
    const transform = svgElement?.getScreenCTM();
    const point = new DOMPoint(e.clientX, e.clientY);
    return transform ? point.matrixTransform(transform.inverse()) : point;
  }

  function getDragMode(x: number, y: number, left: number, right: number): DragMode {
    if (y < PAD_TOP - 8 || y > SVG_H - PAD_BOTTOM + 6) return 'new';

    const leftDist = Math.abs(x - left);
    const rightDist = Math.abs(x - right);
    if (Math.min(leftDist, rightDist) <= 14) {
      return leftDist <= rightDist ? 'left-handle' : 'right-handle';
    }
    return x > left && x < right ? 'pan' : 'new';
  }

  $: cursorMode = isDragging ? dragMode : getDragMode(cursorSvgX, cursorSvgY, boxLeft, boxRight);
  $: timelineCursor = cursorMode === 'pan' ? (isDragging ? 'grabbing' : 'grab')
    : cursorMode === 'new' ? 'crosshair' : 'ew-resize';

  function handleSvgMouseDown(e: MouseEvent) {
    if (histogram.length === 0) return;
    const { x, y } = getTimelinePoint(e);
    cursorSvgX = x;
    cursorSvgY = y;
    dragMode = getDragMode(x, y, boxLeft, boxRight);
    isDragging = true;
    dragAnchorX = dragMode === 'left-handle' ? boxRight : dragMode === 'right-handle' ? boxLeft : x;

    if (dragMode === 'new') {
      const clickedDate = xToDate(x);
      startDate = clickedDate;
      endDate = clickedDate;
    }

    closePopovers();
  }

  function handleWindowMouseMove(e: MouseEvent) {
    if (!svgElement) return;
    if (!isDragging) {
      const rect = svgElement.getBoundingClientRect();
      if (
        e.clientX < rect.left - 20 ||
        e.clientX > rect.right + 20 ||
        e.clientY < rect.top - 20 ||
        e.clientY > rect.bottom + 20
      ) {
        if (hoveredPoint !== null) hoveredPoint = null;
        return;
      }
    }

    const { x, y } = getTimelinePoint(e);
    cursorSvgX = x;
    cursorSvgY = y;

    if (points.length > 0) {
      const closest = points.reduce((best, p) => {
        const d = Math.abs(p.x - x);
        return d < Math.abs(best.x - x) ? p : best;
      }, points[0]);
      hoveredPoint = Math.abs(closest.x - x) < 30 ? closest : null;
    }

    if (!isDragging || dragAnchorX === null) return;

    if (dragMode === 'new' || dragMode === 'left-handle' || dragMode === 'right-handle') {
      const minX = Math.min(dragAnchorX, x);
      const maxX = Math.max(dragAnchorX, x);
      startDate = xToDate(minX);
      endDate = xToDate(maxX);
    } else if (dragMode === 'pan') {
      const deltaX = x - dragAnchorX;
      dragAnchorX = x;
      const curLeft = boxLeft;
      const newLeft = Math.max(PAD_X, Math.min(PAD_X + chartWidth - boxWidth, curLeft + deltaX));
      const newRight = newLeft + boxWidth;
      startDate = xToDate(newLeft);
      endDate = xToDate(newRight);
    }
  }

  function handleWindowMouseUp() {
    if (isDragging) {
      isDragging = false;
      dragAnchorX = null;
      if (startDate === endDate && hoveredPoint) {
        handlePointClick(hoveredPoint);
      }
    }
  }

  function handlePointClick(p: Point) {
    startDate = p.first;
    endDate = p.last;
  }

  // ─── Available Years & Months Computation ───────────────────────────────────
  $: availableYears = (() => {
    const yearsSet = new Set<string>();
    for (const h of histogram) {
      const y = h.month.split('-')[0];
      if (y) yearsSet.add(y);
    }
    if (yearsSet.size === 0) {
      if (normalizedMinDate) yearsSet.add(normalizedMinDate.slice(0, 4));
      if (normalizedMaxDate) yearsSet.add(normalizedMaxDate.slice(0, 4));
    }
    return Array.from(yearsSet).sort((a, b) => b.localeCompare(a));
  })();

  $: availableMonths = histogram.map((h) => ({
    month: h.month,
    year: h.month.split('-')[0],
    shortLabel: formatMonthShort(h.month),
    fullLabel: formatMonthFull(h.month),
    count: h.count,
  }));

  // A partial year, a month and a recent range can cover exactly the same dates.
  let chosenPreset: { id: string; start: string; end: string } | undefined;

  function setYearRecap(year: string) {
    [startDate, endDate] = clipRange(`${year}-01-01`, `${year}-12-31`, domainStart, domainEnd);
    chosenPreset = { id: 'year-' + year, start: startDate, end: endDate };
    closePopovers();
  }

  function setMonthPreset(monthStr: string) {
    if (!monthStr) return;
    [startDate, endDate] = clipRange(`${monthStr}-01`, monthEnd(monthStr), domainStart, domainEnd);
    chosenPreset = { id: 'month-' + monthStr, start: startDate, end: endDate };
    closePopovers();
  }

  function setPreset(preset: 'all' | '30d' | '6m' | '1y') {
    if (!normalizedMaxDate && histogram.length === 0) return;
    if (preset === 'all') {
      startDate = '';
      endDate = '';
    } else {
      [startDate, endDate] = relativeRange(preset, domainStart, domainEnd);
    }
    chosenPreset = { id: preset, start: startDate, end: endDate };
    closePopovers();
  }

  function relativeRange(preset: '30d' | '6m' | '1y', min: string, max: string) {
    const end = new Date(max);
    const start = new Date(end);

    if (preset === '30d') {
      start.setUTCDate(end.getUTCDate() - 30);
    } else if (preset === '6m') {
      start.setUTCMonth(end.getUTCMonth() - 6);
    } else if (preset === '1y') {
      start.setUTCFullYear(end.getUTCFullYear() - 1);
    }

    return clipRange(formatDate(start), formatDate(end), min, max);
  }

  $: isFiltered = Boolean((startDate && startDate !== normalizedMinDate) || (endDate && endDate !== normalizedMaxDate));

  // Determine active preset reactively
  $: activePreset = (() => {
    if (!startDate && !endDate) return 'all';
    if (chosenPreset && chosenPreset.start === startDate && chosenPreset.end === endDate) return chosenPreset.id;
    if (startDate === domainStart && endDate === domainEnd) return 'all';
    for (const y of availableYears) {
      const [first, last] = clipRange(`${y}-01-01`, `${y}-12-31`, domainStart, domainEnd);
      if (startDate === first && endDate === last) {
        return `year-${y}`;
      }
    }
    for (const m of availableMonths) {
      const [first, last] = clipRange(`${m.month}-01`, monthEnd(m.month), domainStart, domainEnd);
      if (startDate === first && endDate === last) {
        return `month-${m.month}`;
      }
    }
    if (domainEnd && endDate === domainEnd) {
      for (const preset of ['30d', '6m', '1y'] as const) {
        if (startDate === relativeRange(preset, domainStart, domainEnd)[0]) return preset;
      }
    }
    return 'custom';
  })();

  $: activeMonthLabel = (() => {
    if (activePreset.startsWith('month-')) {
      const mKey = activePreset.replace('month-', '');
      const found = availableMonths.find((m) => m.month === mKey);
      return found ? `${found.fullLabel} (${found.count})` : formatMonthFull(mKey);
    }
    return 'Choose month';
  })();

  // ─── Custom Popovers State ──────────────────────────────────────────────────
  let showMonthDropdown = false;
  let activeCalendarPicker: 'start' | 'end' | null = null;
  let calViewYear = 2024;
  let calViewMonth = 0; // 0..11
  $: calendarMonth = `${calViewYear}-${String(calViewMonth + 1).padStart(2, '0')}`;

  function closePopovers() {
    showMonthDropdown = false;
    activeCalendarPicker = null;
  }

  function openCalendar(target: 'start' | 'end') {
    showMonthDropdown = false;
    activeCalendarPicker = target;
    const initialDateStr = target === 'start' ? startDate || domainStart : endDate || domainEnd;
    if (initialDateStr) {
      const [y, m] = initialDateStr.split('-').map((v) => parseInt(v, 10));
      calViewYear = y;
      calViewMonth = m - 1;
    } else if (normalizedMaxDate) {
      const [y, m] = normalizedMaxDate.split('-').map((v) => parseInt(v, 10));
      calViewYear = y;
      calViewMonth = m - 1;
    } else {
      const now = new Date();
      calViewYear = now.getFullYear();
      calViewMonth = now.getMonth();
    }
  }

  function nextCalMonth() {
    if (calViewMonth === 11) {
      calViewMonth = 0;
      calViewYear += 1;
    } else {
      calViewMonth += 1;
    }
  }

  function prevCalMonth() {
    if (calViewMonth === 0) {
      calViewMonth = 11;
      calViewYear -= 1;
    } else {
      calViewMonth -= 1;
    }
  }

  // Calendar matrix calculation
  interface CalCell {
    dayNum: number;
    dateStr: string;
    isCurrentMonth: boolean;
    isInRange: boolean;
    isStart: boolean;
    isEnd: boolean;
    isDisabled: boolean;
  }

  $: calDays = (() => {
    const days: CalCell[] = [];
    const firstDayIndex = (new Date(calViewYear, calViewMonth, 1).getDay() + 6) % 7; // Monday = 0
    const daysInCurMonth = new Date(calViewYear, calViewMonth + 1, 0).getDate();
    const daysInPrevMonth = new Date(calViewYear, calViewMonth, 0).getDate();

    // Previous month padding
    for (let i = firstDayIndex - 1; i >= 0; i--) {
      const dayNum = daysInPrevMonth - i;
      const prevM = calViewMonth === 0 ? 12 : calViewMonth;
      const prevY = calViewMonth === 0 ? calViewYear - 1 : calViewYear;
      const dateStr = `${prevY}-${String(prevM).padStart(2, '0')}-${String(dayNum).padStart(2, '0')}`;
      days.push({
        dayNum,
        dateStr,
        isCurrentMonth: false,
        isInRange: Boolean(startDate && endDate && dateStr >= startDate && dateStr <= endDate),
        isStart: dateStr === startDate,
        isEnd: dateStr === endDate,
        isDisabled: Boolean((normalizedMinDate && dateStr < normalizedMinDate) || (normalizedMaxDate && dateStr > normalizedMaxDate)),
      });
    }

    // Current month days
    for (let d = 1; d <= daysInCurMonth; d++) {
      const dateStr = `${calViewYear}-${String(calViewMonth + 1).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
      days.push({
        dayNum: d,
        dateStr,
        isCurrentMonth: true,
        isInRange: Boolean(startDate && endDate && dateStr >= startDate && dateStr <= endDate),
        isStart: dateStr === startDate,
        isEnd: dateStr === endDate,
        isDisabled: Boolean((normalizedMinDate && dateStr < normalizedMinDate) || (normalizedMaxDate && dateStr > normalizedMaxDate)),
      });
    }

    // Next month padding to fill grid
    const remaining = (7 - (days.length % 7)) % 7;
    for (let n = 1; n <= remaining; n++) {
      const nextM = calViewMonth === 11 ? 1 : calViewMonth + 2;
      const nextY = calViewMonth === 11 ? calViewYear + 1 : calViewYear;
      const dateStr = `${nextY}-${String(nextM).padStart(2, '0')}-${String(n).padStart(2, '0')}`;
      days.push({
        dayNum: n,
        dateStr,
        isCurrentMonth: false,
        isInRange: Boolean(startDate && endDate && dateStr >= startDate && dateStr <= endDate),
        isStart: dateStr === startDate,
        isEnd: dateStr === endDate,
        isDisabled: Boolean((normalizedMinDate && dateStr < normalizedMinDate) || (normalizedMaxDate && dateStr > normalizedMaxDate)),
      });
    }

    return days;
  })();

  function handleSelectCalDay(cell: CalCell) {
    if (cell.isDisabled) return;
    if (activeCalendarPicker === 'start') {
      startDate = cell.dateStr;
      if (endDate && endDate < startDate) {
        endDate = startDate;
      }
      activeCalendarPicker = 'end'; // seamlessly guide user to select end date
    } else if (activeCalendarPicker === 'end') {
      if (startDate && cell.dateStr < startDate) {
        endDate = startDate;
        startDate = cell.dateStr;
      } else {
        endDate = cell.dateStr;
      }
      activeCalendarPicker = null; // complete selection
    }
  }

  // Click outside helper
  function handleDocumentClick(e: MouseEvent) {
    const target = e.target as HTMLElement;
    if (!target.closest('.popover-container') && !target.closest('.custom-picker-trigger') && !target.closest('.month-select-wrapper')) {
      closePopovers();
    }
  }
</script>

<NavigationState record={false} name="date-month-menu:{title}" bind:value={showMonthDropdown} initial={false} layer={true} />
<NavigationState record={false} name="date-picker:{title}" bind:value={activeCalendarPicker} initial={null} layer={true} />
<NavigationState record={false} group="date-picker:{title}" name="date-year:{title}" bind:value={calViewYear} initial={2024} layer={false} />
<NavigationState record={false} group="date-picker:{title}" name="date-month:{title}" bind:value={calViewMonth} initial={0} layer={false} />

<svelte:window
  on:mousemove={handleWindowMouseMove}
  on:mouseup={handleWindowMouseUp}
  on:click={handleDocumentClick}
  on:keydown={(event) => { if (event.key === 'Escape') closePopovers(); }}
/>

<div class="range-picker card" class:activity class:theme-purple={isPurple}>
  <!-- Header Bar -->
  <div class="header">
    <div class="title-group">
      <Activity size={16} />
      <span class="title-sm font-semibold">{title}</span>
      {#if loading}
        <span class="range-count-placeholder"><Skeleton height="22px" /></span>
      {:else if totalCount > 0}
        <span class="range-count badge {isFiltered ? (isPurple ? 'badge-purple' : 'badge-yellow') : 'badge-neutral'} tabular-nums">
          <span>{selectedCount} of {totalCount} memories ({Math.round((selectedCount / totalCount) * 100)}%)</span>
        </span>
      {/if}
      {#if isFiltered}
        <button type="button" class="reset-btn" on:click={() => setPreset('all')}>
          <RotateCcw size={13} /> Reset
        </button>
      {/if}
    </div>

    <!-- Quick Presets Pills (Relative & Year Recaps) -->
    <div class="presets-row-wrap" inert={loading || (reserveTimeline && !domainStart)}>
      <div class="presets">
        <button
          type="button"
          class="preset-btn"
          class:active={activePreset === 'all'}
          on:click={() => setPreset('all')}
        >
          All dates
        </button>

        {#each availableYears as yr}
          <button
            type="button"
            class="preset-btn"
            class:active={activePreset === `year-${yr}`}
            on:click={() => setYearRecap(yr)}
            title="Select available dates in {yr}"
          >
            <span>{yr}</span>
          </button>
        {/each}

        <button
          type="button"
          class="preset-btn"
          class:active={activePreset === '30d'}
          on:click={() => setPreset('30d')}
        >
          30 days
        </button>
        <button
          type="button"
          class="preset-btn"
          class:active={activePreset === '6m'}
          on:click={() => setPreset('6m')}
        >
          6 months
        </button>
        <button
          type="button"
          class="preset-btn"
          class:active={activePreset === '1y'}
          on:click={() => setPreset('1y')}
        >
          1 year
        </button>


      </div>

      <!-- Custom Styled Month Quick Selector Popover -->
      {#if loading}
        <Skeleton width="min(30%, 132px)" height="27px" />
      {:else if !activity && availableMonths.length > 0}
        <div class="month-selector-group">
          <div class="month-select-wrapper">
            <button
              type="button"
              class="month-select-trigger tabular-nums"
              bind:this={monthTrigger}
              class:active={showMonthDropdown || activePreset.startsWith('month-')}
              on:click|stopPropagation={() => {
                showMonthDropdown = !showMonthDropdown;
                activeCalendarPicker = null;
              }}
              aria-label="Choose archive month, {activeMonthLabel}"
              aria-expanded={showMonthDropdown}
            >
              <Calendar size={14} />
              <span class="truncate">{activeMonthLabel}</span>
              {#if showMonthDropdown}
                <ChevronUp size={12} class="text-muted" />
              {:else}
                <ChevronDown size={12} class="text-muted" />
              {/if}
            </button>

            {#if showMonthDropdown}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div class="custom-dropdown-popover popover-container" popover="manual"
                use:pickerPopover={{ trigger: monthTrigger, close: closePopovers }} on:click|stopPropagation>
                <div class="dropdown-popover-header">
                  <span class="font-bold text-white text-xs">Available months</span>
                  <span class="badge badge-neutral text-xs tabular-nums">{availableMonths.length}</span>
                </div>
                <div class="dropdown-popover-list">
                  {#each availableMonths as m}
                    <button
                      type="button"
                      class="dropdown-popover-item tabular-nums"
                      class:active={activePreset === `month-${m.month}`}
                      on:click={() => setMonthPreset(m.month)}
                    >
                      <span class="m-full-label">{m.fullLabel}</span>
                      <span class="m-count-pill">{m.count} memories</span>
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>

          <!-- Quick Month Pills (Latest 3 available months) -->
          <div class="quick-month-pills">
            {#each availableMonths.slice(-3).reverse() as m}
              <button
                type="button"
                class="month-pill-btn"
                class:active={activePreset === `month-${m.month}`}
                on:click={() => setMonthPreset(m.month)}
                title="Select {m.fullLabel} ({m.count} memories)"
              >
                {m.shortLabel}
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </div>

  <!-- Continuous Smooth Curve Timeline -->
  {#if activity}
    <div class="activity-months" aria-label="Interaction months">
      {#each histogram.slice().reverse() as m}
        <button class:active={activePreset === 'month-' + m.month} on:click={() => setMonthPreset(m.month)}
          title={formatMonthFull(m.month) + ' · ' + m.count + ' interactions'}>
          {formatMonthFull(m.month)} <b>{m.count.toLocaleString()}</b>
        </button>
      {/each}
    </div>
  {:else if loading || (reserveTimeline && !histogram.length)}
    <div class="timeline-interactive-area">
      <div class="timeline-hint-row">
        {#if loading}
          <Skeleton width="min(65%, 260px)" />
        {/if}
      </div>
      <div class="svg-canvas-container timeline-placeholder">
        {#if loading}
          <Skeleton width="94%" height="82%" />
        {:else}
          <span>No dates to display</span>
        {/if}
      </div>
    </div>
  {:else if histogram.length > 0}
    <div class="timeline-interactive-area">
      <!-- Concise Hover Status & Guidance Bar -->
      <div class="timeline-hint-row">
        <span class="hint-text">
          Drag to select or move a range. Drag an edge to resize.
        </span>
        <span class="hover-stat tabular-nums">
          {#if hoveredPoint}
            <span class="hover-count">{formatMonthFull(hoveredPoint.month)}: <strong>{hoveredPoint.count} memories</strong></span>
          {:else}
            <span class="stat-placeholder">Hover for counts</span>
          {/if}
        </span>
      </div>

      <!-- SVG Continuous Line & Area Canvas -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="svg-canvas-container" style:cursor={timelineCursor} bind:clientWidth={measuredWidth} on:mousedown={handleSvgMouseDown}>
        <svg
          bind:this={svgElement}
          class="timeline-svg"
          viewBox="0 0 {svgWidth} {SVG_H}"
        >
          <defs>
            <linearGradient id="area-grad-dimmed" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color={'var(--text-muted)'} stop-opacity="0.12" />
              <stop offset="100%" stop-color={'var(--text-muted)'} stop-opacity="0.0" />
            </linearGradient>

            <linearGradient id="area-grad-active-{accentColor}" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color={activeGradient0} stop-opacity={isPurple ? '0.45' : '0.38'} />
              <stop offset="60%" stop-color={activeGradient1} stop-opacity={isPurple ? '0.2' : '0.15'} />
              <stop offset="100%" stop-color={activeGradient2} stop-opacity="0.0" />
            </linearGradient>

            <clipPath id="selection-clip-{accentColor}">
              <rect x={boxLeft} y="0" width={boxWidth} height={SVG_H} />
            </clipPath>
          </defs>

          <!-- 1. Grid Horizontal Baseline -->
          <line
            x1={PAD_X}
            y1={SVG_H - PAD_BOTTOM}
            x2={svgWidth - PAD_X}
            y2={SVG_H - PAD_BOTTOM}
            stroke="rgba(255, 255, 255, 0.12)"
            stroke-width="1"
          />

          <!-- 2. Base Dimmed Continuous Curve -->
          <path
            d={curvePaths.areaStr}
            fill="url(#area-grad-dimmed)"
            opacity="0.6"
          />
          <path
            d={curvePaths.pathStr}
            fill="none"
            stroke="rgba(255, 255, 255, 0.22)"
            stroke-width="1.8"
            stroke-linecap="round"
          />

          <!-- 3. Active Glowing In-Range Curve -->
          <g clip-path="url(#selection-clip-{accentColor})">
            <path
              d={curvePaths.areaStr}
              fill="url(#area-grad-active-{accentColor})"
            />
            <path
              d={curvePaths.pathStr}
              fill="none"
              stroke={activeColor}
              stroke-width="2.5"
              stroke-linecap="round"
            />
          </g>

          <!-- 4. Interactive Selection Box -->
          <g class="selection-group">
            <rect
              x={boxLeft}
              y={PAD_TOP - 6}
              width={boxWidth}
              height={CHART_H + 12}
              fill={activeBoxFill}
              stroke={activeBoxStroke}
              stroke-width="1"
              rx="4"
              class="selection-rect"
            />

            <!-- Left Handle -->
            <g class="handle left-handle" transform="translate({boxLeft}, 0)">
              <line
                x1="0"
                y1={PAD_TOP - 8}
                x2="0"
                y2={SVG_H - PAD_BOTTOM + 2}
                stroke={activeColor}
                stroke-width="2"
                stroke-linecap="round"
              />
              <rect
                x="-5"
                y={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 - 12}
                width="10"
                height="24"
                rx="4"
                fill={activeColor}
                stroke="#111116"
                stroke-width="1.5"
              />
              <line
                x1="-1.5"
                y1={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 - 5}
                x2="-1.5"
                y2={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 + 5}
                stroke="#000000"
                stroke-width="1"
              />
              <line
                x1="1.5"
                y1={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 - 5}
                x2="1.5"
                y2={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 + 5}
                stroke="#000000"
                stroke-width="1"
              />
            </g>

            <!-- Right Handle -->
            <g class="handle right-handle" transform="translate({boxRight}, 0)">
              <line
                x1="0"
                y1={PAD_TOP - 8}
                x2="0"
                y2={SVG_H - PAD_BOTTOM + 2}
                stroke={activeColor}
                stroke-width="2"
                stroke-linecap="round"
              />
              <rect
                x="-5"
                y={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 - 12}
                width="10"
                height="24"
                rx="4"
                fill={activeColor}
                stroke="#111116"
                stroke-width="1.5"
              />
              <line
                x1="-1.5"
                y1={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 - 5}
                x2="-1.5"
                y2={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 + 5}
                stroke="#000000"
                stroke-width="1"
              />
              <line
                x1="1.5"
                y1={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 - 5}
                x2="1.5"
                y2={(PAD_TOP + SVG_H - PAD_BOTTOM) / 2 + 5}
                stroke="#000000"
                stroke-width="1"
              />
            </g>
          </g>

          <!-- 5. Month Markers & Baseline Labels -->
          {#each points as p, i}
            {@const inRange = (!startDate || p.last >= startDate) && (!endDate || p.first <= endDate)}

            <line
              x1={p.x}
              y1={SVG_H - PAD_BOTTOM}
              x2={p.x}
              y2={SVG_H - PAD_BOTTOM + (p.isFirstOfYear ? 6 : 3)}
              stroke={p.isFirstOfYear ? 'rgba(255,255,255,0.4)' : 'rgba(255,255,255,0.15)'}
              stroke-width={p.isFirstOfYear ? 1.5 : 1}
            />

            <circle
              cx={p.x}
              cy={p.y}
              r={inRange ? 3.5 : 2}
              fill={inRange ? activeColor : 'rgba(255, 255, 255, 0.3)'}
              stroke="#0a0a0e"
              stroke-width="1.5"
              class="point-circle"
              class:point-active={inRange}
              class:point-hovered={hoveredPoint?.month === p.month}
            />

            {#if labelIndices.has(i)}
              <text
                x={p.x}
                y={SVG_H - 12}
                text-anchor="middle"
                font-size="10"
                font-family="inherit"
                fill={p.isFirstOfYear ? '#ffffff' : inRange ? activeColor : 'rgba(255, 255, 255, 0.45)'}
                font-weight={p.isFirstOfYear || inRange ? '600' : '400'}
              >
                {p.label}
              </text>
            {/if}
          {/each}

          <!-- 6. Cursor Tracking Guide Line -->
          {#if isDragging || hoveredPoint}
            <line
              x1={cursorSvgX}
              y1={PAD_TOP - 8}
              x2={cursorSvgX}
              y2={SVG_H - PAD_BOTTOM}
              stroke={isPurple ? 'rgba(192, 132, 252, 0.5)' : 'rgba(255, 230, 0, 0.5)'}
              stroke-dasharray="3,3"
              stroke-width="1"
            />
          {/if}
        </svg>
      </div>
    </div>
  {/if}

  <!-- Dual Interactive Native-Feeling Calendar Inputs -->
  <div class="calendar-inputs-row" inert={loading || (reserveTimeline && !domainStart)}>
    {#each ['start', 'end'] as side}
      {@const isStart = side === 'start'}
      {@const date = isStart ? startDate || domainStart : endDate || domainEnd}
      <button
        type="button"
        class="custom-picker-trigger tabular-nums"
        class:active={activeCalendarPicker === side}
        aria-expanded={activeCalendarPicker === side}
        on:click|stopPropagation={(event) => {
          calendarTrigger = event.currentTarget;
          openCalendar(isStart ? 'start' : 'end');
        }}
      >
        <Calendar size={15} />
        <span>{isStart ? 'Start date' : 'End date'}</span>
        <strong>{formatDisplayDate(date) || 'Choose date'}</strong>
        <ChevronDown size={14} />
      </button>
    {/each}

    {#if activeCalendarPicker !== null}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="calendar-matrix-popover popover-container" popover="manual"
        use:pickerPopover={{ trigger: calendarTrigger, close: closePopovers, alignEnd: calendarTrigger.matches(':last-of-type') }}
        on:click|stopPropagation>
        <!-- Popover Top Mode Tabs & Close -->
        <div class="cal-popover-top-bar">
          <div class="cal-mode-tabs tabular-nums">
            <button
              type="button"
              class="cal-mode-tab"
              class:active={activeCalendarPicker === 'start'}
              on:click={() => (activeCalendarPicker = 'start')}
            >
              <span>Start date</span>
            </button>
            <button
              type="button"
              class="cal-mode-tab"
              class:active={activeCalendarPicker === 'end'}
              on:click={() => (activeCalendarPicker = 'end')}
            >
              <span>End date</span>
            </button>
          </div>

          <button
            type="button"
            class="cal-close-btn"
            on:click={closePopovers}
            title="Close calendar"
          >
            <X size={14} />
          </button>
        </div>

        <!-- Month Navigation Bar -->
        <div class="cal-month-nav-row">
          <button type="button" class="cal-nav-btn" on:click={prevCalMonth} title="Previous month" disabled={Boolean(domainStart && calendarMonth <= domainStart.slice(0, 7))}>
            <ChevronLeft size={16} />
          </button>
          <span class="cal-month-heading tabular-nums font-bold">
            {FULL_MONTH_NAMES[calViewMonth]} {calViewYear}
          </span>
          <button type="button" class="cal-nav-btn" on:click={nextCalMonth} title="Next month" disabled={Boolean(domainEnd && calendarMonth >= domainEnd.slice(0, 7))}>
            <ChevronRight size={16} />
          </button>
        </div>

        <!-- Days of Week Header -->
        <div class="cal-weekdays-row tabular-nums">
          <span>Mo</span>
          <span>Tu</span>
          <span>We</span>
          <span>Th</span>
          <span>Fr</span>
          <span>Sa</span>
          <span>Su</span>
        </div>

        <!-- Calendar Days Grid -->
        <div class="cal-grid">
          {#each calDays as cell}
            {#if cell.isDisabled}
              <span aria-hidden="true"></span>
            {:else}
              <button
                type="button"
                class="cal-day-cell tabular-nums"
                class:other-month={!cell.isCurrentMonth}
                class:in-range={cell.isInRange}
                class:is-start={cell.isStart}
                class:is-end={cell.isEnd}
                on:click={() => handleSelectCalDay(cell)}
                aria-label={cell.dateStr}
                title={cell.dateStr}
              >
                <span>{cell.dayNum}</span>
              </button>
            {/if}
          {/each}
        </div>

        <!-- Popover Quick Action Footer -->
        <div class="cal-popover-footer">
          <div class="cal-footer-info tabular-nums text-xs text-muted">
            {#if startDate && endDate}
              <span>{formatDisplayDate(startDate)} – {formatDisplayDate(endDate)}</span>
            {:else if startDate}
              <span>From {formatDisplayDate(startDate)}</span>
            {/if}
          </div>

          <div class="cal-footer-actions">
            <button
              type="button"
              class="btn-cal-action"
              on:click={() => setPreset('all')}
            >
              Reset
            </button>
            <button
              type="button"
              class="btn-cal-action btn-cal-action-done"
              on:click={closePopovers}
            >
              <Check size={12} />
              <span>Done</span>
            </button>
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .range-picker {
    --accent: var(--accent-yellow);
    --tint: color-mix(in srgb, var(--accent) 11%, transparent);
    --outline: color-mix(in srgb, var(--accent) 32%, transparent);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    padding: 16px 18px;
    container-type: inline-size;
  }
  .theme-purple { --accent: var(--accent-recap); }
  .activity { --accent: #9adaff; }
  .header { display: grid; gap: 12px; }
  .title-group, .presets-row-wrap, .month-selector-group, .quick-month-pills, .presets {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .title-group { min-height: 23px; }
  .title-group > :global(svg), .hover-count { color: var(--accent); }
  .range-count-placeholder { width: min(172px, 100%); }
  .range-count { white-space: normal; }
  .presets-row-wrap { justify-content: space-between; }
  .presets, .cal-mode-tabs {
    display: flex;
    gap: 2px;
    padding: 3px;
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
  }
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 5px 9px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font: 500 var(--type-support) var(--font-ui);
    color: var(--text-secondary);
    cursor: pointer;
  }
  button:enabled:hover { background: var(--bg-card-hover); color: var(--text-main); }
  button:disabled { opacity: .4; cursor: default; }
  button.active, button.active:hover {
    color: var(--accent);
    border-color: var(--outline);
    background: var(--tint);
  }
  .reset-btn { margin-left: auto; }
  .quick-month-pills { gap: 2px; }
  .month-select-trigger, .custom-picker-trigger {
    background: var(--bg-input);
    border-color: var(--border-medium);
    min-height: 34px;
    color: var(--text-main);
    gap: 8px;
  }
  .month-select-trigger :global(svg), .custom-picker-trigger :global(svg) { color: var(--text-muted); }
  .timeline-placeholder { display: grid; place-items: center; color: var(--text-secondary); font-size: var(--type-support); }
  .timeline-interactive-area {
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 10px 12px 4px;
  }
  .timeline-hint-row {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--type-caption);
    color: var(--text-secondary);
  }
  .hover-stat { flex: none; }
  .svg-canvas-container { height: 130px; user-select: none; }
  .timeline-svg { width: 100%; height: 100%; display: block; }
  .calendar-inputs-row { display: grid; grid-template-columns: repeat(2, minmax(0,1fr)); gap: 10px; }
  .custom-picker-trigger { min-height: 38px; padding-inline: 12px; }
  .custom-picker-trigger span { color: var(--text-secondary); }
  .custom-picker-trigger strong { margin-left: auto; font-weight: 600; }
  @container (max-width: 470px) {
    .calendar-inputs-row { grid-template-columns: 1fr; }
    .stat-placeholder { display: none; }
  }

  .popover-container {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 10px;
    background: var(--bg-card);
    color: var(--text-main);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 38px #0009;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .custom-dropdown-popover { width: 260px; padding: 6px; }
  .custom-dropdown-popover:popover-open { display: flex; flex-direction: column; }
  .dropdown-popover-header, .cal-popover-top-bar, .cal-month-nav-row, .cal-popover-footer, .dropdown-popover-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .dropdown-popover-header { padding: 4px 8px 8px; }
  .dropdown-popover-list { max-height: 260px; overflow: auto; overscroll-behavior: contain; }
  .dropdown-popover-item { width: 100%; padding: 7px 8px; }
  .m-count-pill { font-size: var(--type-caption); font-variant-numeric: tabular-nums; }
  .calendar-matrix-popover { width: 324px; }
  .cal-month-nav-row { margin: 6px 0; font-size: var(--type-control); }
  .cal-weekdays-row, .cal-grid { display: grid; grid-template-columns: repeat(7, 1fr); gap: 2px; }
  .cal-weekdays-row { text-align: center; color: var(--text-muted); font-size: var(--type-caption); margin-bottom: 4px; }
  .cal-day-cell { min-height: 28px; padding: 0; color: var(--text-main); }
  .other-month { color: var(--text-muted); }
  .in-range { background: var(--tint); }
  .cal-day-cell:enabled:hover { border-color: var(--accent); }
  .cal-day-cell:is(.is-start, .is-end), .btn-cal-action-done {
    background: var(--accent);
    color: var(--text-inverse);
    font-weight: 650;
  }
  .cal-popover-footer { border-top: 1px solid var(--border-subtle); margin-top: 8px; padding-top: 8px; flex-wrap: wrap; }
  .cal-footer-actions { display: flex; margin-left: auto; gap: 4px; }
  .activity-months {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 6px;
    max-height: max(96px, calc(100dvh - 420px));
    overflow: auto;
    overscroll-behavior: contain;
    padding: 4px;
    scrollbar-color: #7896aa transparent;
  }
  .activity-months button { font:500 12px var(--font-ui); background:var(--bg-input); color:var(--text-secondary); border:1px solid var(--border-medium); border-radius:8px; padding:10px; display:flex; align-items:center; justify-content:space-between; gap:6px; cursor:pointer; }
  .activity-months b { color:#a1dfff; }
  .activity-months button:hover, .activity-months .active { border-color:#8ed7ff; background:#80ccee20; color:white; }

</style>
