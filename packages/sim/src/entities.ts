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
  return isAgent(type) || (isMachineType(type) && (BUILDINGS[type].compute ?? 0) > 0);
}

/** A person works in it: it needs a seat, and coffee keeps them at full speed. Agents with an approver count too. */
export function hasHuman(m: Pick<MachineEntity, 'type' | 'approver'>): boolean {
  return !!BUILDINGS[m.type as MachineType]?.human || !!m.approver;
}

/** A human who drinks coffee: anyone at a desk (approvers sit at the agent, with no coffee port). */
export function drinksCoffee(type: EntityType): boolean {
  return isMachineType(type) && !!BUILDINGS[type].human;
}

/** Produces its output with no input and no power: runs in stage 1 (coal mines, coffee machines, ticket boards). */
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

/** Whether a machine's input ports take items of `kind`. */
export function acceptsKind(type: BuildingType, kind: Item['kind']): boolean {
  const input = isMachineType(type) ? BUILDINGS[type].input : undefined;
  return !!input && (input.kind === kind || !!input.alsoAccepts?.includes(kind));
}

export const PLACEABLE: readonly EntityType[] = [
  'belt',
  'consultancy',
  'ticketBoard',
  'coffeeMachine',
  'devDesk',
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
