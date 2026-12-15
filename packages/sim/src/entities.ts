import { BUILDINGS, CONNECTIONS, INPUT_BUFFER_CYCLES, getModel, type BuildingDef, type MachineType } from './config';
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
  return isAgent(type);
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
  return agentStats(m, src)?.compute ?? 0;
}

/** Ticks per cycle at full speed (0 for machines that run no cycle). */
export function cycleTicks(m: MachineEntity, src: BlueprintSource): number {
  return agentStats(m, src)?.cycleTicks ?? BUILDINGS[m.type].cycleTicks;
}

/** How many input items one cycle consumes. */
export function inputPerCycle(m: MachineEntity): number {
  if (BUILDINGS[m.type].agent === 'coder') return getModel(m.model!).coder.dataPerBlock;
  return BUILDINGS[m.type].input?.perCycle ?? 0;
}

export function inputCapacity(m: MachineEntity): number {
  return BUILDINGS[m.type].input?.buffer ?? inputPerCycle(m) * INPUT_BUFFER_CYCLES;
}

/** The item kind a machine takes on its input ports, or null if it takes none (or anything). */
export function inputKind(type: BuildingType): Item['kind'] | null {
  return isMachineType(type) ? (BUILDINGS[type].input?.kind ?? null) : null;
}

export const PLACEABLE: readonly EntityType[] = [
  'belt',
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
