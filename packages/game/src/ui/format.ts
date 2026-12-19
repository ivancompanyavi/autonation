/** Small helpers shared by the DOM panels. */
export const $ = (id: string): HTMLElement => document.getElementById(id)!;

export function fmt(n: number): string {
  return Number.isInteger(n) ? String(n) : n.toFixed(1);
}

export const FLOW_LABELS: Record<string, string> = {
  coal: 'Coal',
  data: 'Data',
  code: 'Code blocks',
  feature: 'Features',
  story: 'User stories',
  junior: 'Junior developers',
  intermediate: 'Intermediate developers',
  senior: 'Senior developers',
  bug: 'Bugs',
  coffee: 'Coffee',
  reject: 'Rejects',
  item: 'Items',
};

/** Game seconds as m:ss. */
export function clock(seconds: number): string {
  const s = Math.round(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** Dollars, short: $950k, $1.2M, $3.4B. */
export function money(n: number): string {
  const abs = Math.abs(n);
  const short = (v: number, unit: string) => `$${v >= 100 ? Math.round(v) : v.toFixed(1).replace(/\.0$/, '')}${unit}`;
  if (abs >= 1e12) return short(n / 1e12, 'T');
  if (abs >= 1e9) return short(n / 1e9, 'B');
  if (abs >= 1e6) return short(n / 1e6, 'M');
  if (abs >= 1e3) return short(n / 1e3, 'k');
  return `$${Math.round(n)}`;
}
