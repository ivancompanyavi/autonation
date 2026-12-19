/** The tool list: buttons, shortcut keys and what each tool is. Names come from the sim. */
import { entityName, type EntityType } from '@autonation/sim';
import type { Tool } from '../controller';

export interface ToolButton {
  label: string;
  key: string;
  tool: Tool;
}

const PLACE_KEYS: Array<[EntityType, string]> = [
  ['belt', '1'],
  ['university', 'K'],
  ['productOwner', 'B'],
  ['office', 'H'],
  ['bugBash', 'N'],
  ['coffeeMachine', 'F'],
  ['hackathon', 'Y'],
  ['copilotDesk', 'G'],
  ['seniorDesk', 'V'],
  ['labelDesk', 'L'],
  ['coalMine', '2'],
  ['generator', '3'],
  ['dataMine', '4'],
  ['server', '5'],
  ['coder', '6'],
  ['reviewer', '7'],
  ['assembler', '8'],
  ['shipIt', '9'],
  ['trash', '0'],
  ['powerLine', 'Z'],
  ['computeLine', 'C'],
];

export const TOOLS: ToolButton[] = [
  { label: 'Inspect', key: 'Q', tool: { kind: 'inspect' } },
  ...PLACE_KEYS.map(([type, key]) => ({ label: entityName(type), key, tool: { kind: 'place', type } as Tool })),
  { label: 'Move', key: 'M', tool: { kind: 'move' } },
  { label: 'Remove', key: 'X', tool: { kind: 'remove' } },
  { label: 'Clear jam', key: 'J', tool: { kind: 'clearJam' } },
  { label: 'Upgrade model', key: 'U', tool: { kind: 'upgrade' } },
  { label: 'Automate job', key: 'T', tool: { kind: 'automate' } },
];

export function sameTool(a: Tool, b: Tool): boolean {
  return a.kind === b.kind && (a.kind !== 'place' || (b.kind === 'place' && a.type === b.type));
}
