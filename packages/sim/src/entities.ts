import {
  BUILDINGS,
  CONNECTIONS,
  DEVELOPERS,
  DEVELOPER_KINDS,
  HUMANS,
  INPUT_BUFFER_CYCLES,
  getModel,
  type BuildingDef,
  type DeveloperKind,
  type InputSlot,
  type MachineType,
} from './config';
import { appliedBlueprint, blueprintEffect, withBlueprint, type BlueprintSource } from './blueprint';
import type { BuildingType, EntityType, Item, LineType, MachineEntity } from './types';

/*
 * Lookups over the BUILDINGS table. Agents take their numbers from their model, so the helpers
 * that need those take the machine instance.
 */

export const LINE_TYPES: readonly LineType[] = ['powerLine', 'computeLine'];

export function isLine(type: EntityType): type is LineType {
  return type === 'powerLine' || type === 'computeLine';
}

export function isMachineType(type: EntityType): type is MachineType {
  return type in BUILDINGS;
}

/** The table entry of a machine type. */
export function buildingDef(type: MachineType): BuildingDef {
  return BUILDINGS[type];
}

export function isAgent(type: EntityType): type is 'coder' | 'reviewer' {
  return isMachineType(type) && BUILDINGS[type].agent !== undefined;
}

/** Display name of any entity type. */
export function entityName(type: EntityType): string {
  return isMachineType(type) ? BUILDINGS[type].name : CONNECTIONS[type].name;
}

export function sizeOf(type: EntityType): number {
  return isMachineType(type) ? BUILDINGS[type].size : 1;
}

export function needsPower(type: BuildingType): boolean {
  return isMachineType(type) && (BUILDINGS[type].power > 0 || isAgent(type));
}

export function needsCompute(type: BuildingType): boolean {
  return isAgent(type) || (isMachineType(type) && (BUILDINGS[type].compute ?? 0) > 0);
}

export function isDeveloper(kind: Item['kind']): kind is DeveloperKind {
  return (DEVELOPER_KINDS as readonly string[]).includes(kind);
}

/**
 * A human job: developers belted in work here a number of cycles each (Design doc: "A new first
 * phase built from people"). Agents with an approver take any developer as their approver.
 */
export function crewOf(m: Pick<MachineEntity, 'type' | 'approver'>): { accepts: readonly DeveloperKind[]; cycles: number } | undefined {
  const crew = BUILDINGS[m.type as MachineType]?.crew;
  if (crew) return crew;
  return m.approver ? { accepts: DEVELOPER_KINDS, cycles: HUMANS.approverCycles } : undefined;
}

/** A person works in it: it needs developers belted in as its crew. Agents with an approver count too. */
export function hasHuman(m: Pick<MachineEntity, 'type' | 'approver'>): boolean {
  return !!crewOf(m);
}

/** Produces its output with no input and no power: runs in stage 1 (coal mines, universities, coffee machines). */
export function isExtractor(type: EntityType): boolean {
  return isMachineType(type) && !!BUILDINGS[type].output && !BUILDINGS[type].input && !needsPower(type);
}

/**
 * An agent's numbers: its model's spec sheet, changed by the model's applied blueprint in `src`
 * (pass null for the plain spec sheet).
 */
function agentStats(m: MachineEntity, src: BlueprintSource) {
  const role = BUILDINGS[m.type].agent;
  if (!role) return undefined;
  return withBlueprint(getModel(m.model!)[role], blueprintEffect(appliedBlueprint(src, m.model!)));
}

export function powerDemand(m: MachineEntity, src: BlueprintSource): number {
  return agentStats(m, src)?.power ?? BUILDINGS[m.type].power;
}

export function computeDemand(m: MachineEntity, src: BlueprintSource): number {
  return agentStats(m, src)?.compute ?? BUILDINGS[m.type].compute ?? 0;
}

/**
 * The developer an office works with: the one in its current cycle, else the next one waiting,
 * else a junior (what the office is rated at).
 */
export function officeDeveloper(m: Pick<MachineEntity, 'working' | 'input'>): DeveloperKind {
  const dev = (m.working ?? []).find((i) => isDeveloper(i.kind)) ?? (m.input ?? []).find((i) => isDeveloper(i.kind));
  return (dev?.kind as DeveloperKind | undefined) ?? 'junior';
}

/** Ticks per cycle at full speed (0 for machines that run no cycle). Offices: by the developer's level. */
export function cycleTicks(m: MachineEntity, src: BlueprintSource): number {
  const writes = BUILDINGS[m.type].writesCode;
  if (writes) return Math.round(DEVELOPERS[officeDeveloper(m)].cycleTicks / writes.speedFactor);
  return agentStats(m, src)?.cycleTicks ?? BUILDINGS[m.type].cycleTicks;
}

/** Every kind of input a building takes, one slot per kind (most buildings have one). */
export function slotsOf(type: MachineType): readonly InputSlot[] {
  const def = BUILDINGS[type];
  return def.input ? [def.input, ...(def.moreInputs ?? [])] : [];
}

/** Whether `slot` takes items of `kind`. */
export function slotTakes(slot: InputSlot, kind: Item['kind']): boolean {
  return slot.kind === kind || !!slot.alsoAccepts?.includes(kind);
}

/** How many items of `slot` one cycle consumes. */
export function slotPerCycle(m: Pick<MachineEntity, 'type' | 'model'>, slot: InputSlot): number {
  if (BUILDINGS[m.type].agent === 'coder' && slot === BUILDINGS[m.type].input) return getModel(m.model!).coder.dataPerBlock;
  return slot.perCycle;
}

/** How many items of `slot` the input buffer holds. */
export function slotCapacity(m: Pick<MachineEntity, 'type' | 'model'>, slot: InputSlot): number {
  return slot.buffer ?? slotPerCycle(m, slot) * INPUT_BUFFER_CYCLES;
}

/** How many input items one cycle consumes, all slots together. */
export function inputPerCycle(m: MachineEntity): number {
  return slotsOf(m.type).reduce((n, slot) => n + slotPerCycle(m, slot), 0);
}

/** How many input items the buffer holds, all slots together. */
export function inputCapacity(m: MachineEntity): number {
  return slotsOf(m.type).reduce((n, slot) => n + slotCapacity(m, slot), 0);
}

/** The item kind a machine takes on its first input slot, or null if it takes none (or anything). */
export function inputKind(type: BuildingType): Item['kind'] | null {
  return isMachineType(type) ? (BUILDINGS[type].input?.kind ?? null) : null;
}

/** Whether a machine's input ports take items of `kind` into an input slot. */
export function acceptsKind(type: BuildingType, kind: Item['kind']): boolean {
  return isMachineType(type) && slotsOf(type).some((slot) => slotTakes(slot, kind));
}

/** Whether every input slot has what one cycle needs. */
export function hasInputs(m: MachineEntity): boolean {
  return slotsOf(m.type).every((slot) => m.input.filter((i) => slotTakes(slot, i.kind)).length >= slotPerCycle(m, slot));
}

/** The slot an item belongs in, if any. Developers go to an office's developer slot first. */
export function slotFor(type: MachineType, kind: Item['kind']): InputSlot | undefined {
  return slotsOf(type).find((slot) => slotTakes(slot, kind));
}

export const PLACEABLE: readonly EntityType[] = [
  'belt',
  'university',
  'productOwner',
  'office',
  'bugBash',
  'hackathon',
  'coffeeMachine',
  'copilotDesk',
  'seniorDesk',
  'labelDesk',
  'coalMine',
  'generator',
  'dataMine',
  'server',
  'coder',
  'reviewer',
  'assembler',
  'shipIt',
  'trash',
  'powerLine',
  'computeLine',
];
