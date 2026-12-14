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
  reject: 'Rejects',
  item: 'Items',
};
