import {
  AGENT,
  ASSEMBLER,
  COAL_MINE,
  DATA_MINE,
  GENERATOR,
  INPUT_BUFFER_CYCLES,
  SERVER,
  SHIP_IT,
  TRASH,
  getModel,
} from './config';
import type { BuildingType, EntityType, Item, LineType, MachineEntity } from './types';

export const LINE_TYPES: readonly LineType[] = ['powerLine', 'computeLine'];

export function isLine(type: EntityType): type is LineType {
  return type === 'powerLine' || type === 'computeLine';
}

export function isAgent(type: EntityType): type is 'coder' | 'reviewer' {
  return type === 'coder' || type === 'reviewer';
}

export function sizeOf(type: EntityType): number {
  switch (type) {
    case 'coalMine': return COAL_MINE.size;
    case 'generator': return GENERATOR.size;
    case 'dataMine': return DATA_MINE.size;
    case 'server': return SERVER.size;
    case 'assembler': return ASSEMBLER.size;
    case 'shipIt': return SHIP_IT.size;
    case 'trash': return TRASH.size;
    case 'coder':
    case 'reviewer': return AGENT.size;
    default: return 1;
  }
}

export function needsPower(type: BuildingType): boolean {
  return type === 'dataMine' || type === 'server' || type === 'assembler' || isAgent(type);
}

export function needsCompute(type: BuildingType): boolean {
  return isAgent(type);
}

export function powerDemand(m: MachineEntity): number {
  switch (m.type) {
    case 'dataMine': return DATA_MINE.power;
    case 'server': return SERVER.power;
    case 'assembler': return ASSEMBLER.power;
    case 'coder': return getModel(m.model!).coder.power;
    case 'reviewer': return getModel(m.model!).reviewer.power;
    default: return 0;
  }
}

export function computeDemand(m: MachineEntity): number {
  switch (m.type) {
    case 'coder': return getModel(m.model!).coder.compute;
    case 'reviewer': return getModel(m.model!).reviewer.compute;
    default: return 0;
  }
}

/** Ticks per cycle at full speed, for machines that run cycles. */
export function cycleTicks(m: MachineEntity): number {
  switch (m.type) {
    case 'coalMine': return COAL_MINE.cycleTicks;
    case 'dataMine': return DATA_MINE.cycleTicks;
    case 'assembler': return ASSEMBLER.cycleTicks;
    case 'coder': return getModel(m.model!).coder.cycleTicks;
    case 'reviewer': return getModel(m.model!).reviewer.cycleTicks;
    default: return 0;
  }
}

/** How many input items one cycle consumes. */
export function inputPerCycle(m: MachineEntity): number {
  switch (m.type) {
    case 'generator': return 1;
    case 'coder': return getModel(m.model!).coder.dataPerBlock;
    case 'reviewer': return 1;
    case 'assembler': return ASSEMBLER.blocksPerFeature;
    default: return 0;
  }
}

export function inputCapacity(m: MachineEntity): number {
  if (m.type === 'generator') return GENERATOR.coalBuffer;
  return inputPerCycle(m) * INPUT_BUFFER_CYCLES;
}

/** The item kind a machine takes on its input side, or null if it takes none. */
export function inputKind(type: BuildingType): Item['kind'] | null {
  switch (type) {
    case 'generator': return 'coal';
    case 'coder': return 'data';
    case 'reviewer':
    case 'assembler': return 'code';
    case 'shipIt': return 'feature';
    default: return null;
  }
}

/** Sinks accept from every side; other machines only from their input side. */
export function isSink(type: BuildingType): boolean {
  return type === 'shipIt' || type === 'trash';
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
