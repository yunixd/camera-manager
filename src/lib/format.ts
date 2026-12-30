export function formatDateTime(unixSeconds: number): string {
  const d = new Date(unixSeconds * 1000);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** Whole-number axis values in steps of 1, 2 or 5 that cover the data. */
export function niceTicks(min: number, max: number): number[] {
  if (min === max) return [min - 1, min, min + 1];
  const rough = (max - min) / 5;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = Math.max(1, [1, 2, 5, 10].map((m) => m * power).find((s) => s >= rough)!);
  const ticks = [];
  for (let v = Math.floor(min / step) * step; v < max + step; v += step) ticks.push(v);
  return ticks;
}

export function formatGigabytes(bytes: number) {
  return `${(bytes / 1e9).toFixed(1)} GB`;
}

/** How far off the camera clock was, e.g. "2 min 5 s behind" */
export function formatDrift(seconds: number) {
  const total = Math.abs(seconds);
  const parts = [
    [Math.floor(total / 86400), 'd'],
    [Math.floor(total / 3600) % 24, 'h'],
    [Math.floor(total / 60) % 60, 'min'],
    [total % 60, 's'],
  ] as const;
  const text = parts
    .filter(([n]) => n)
    .slice(0, 2)
    .map(([n, unit]) => `${n} ${unit}`)
    .join(' ');
  return `${text} ${seconds < 0 ? 'behind' : 'ahead'}`;
}
