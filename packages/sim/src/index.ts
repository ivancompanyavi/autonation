export * from './config';
export * from './types';
export * from './entities';
export * from './grid';
export * from './view-types';
export { initSim, initSimSync, simReady } from './engine';
export { Sim, createState, syncStateWrites } from './sim';
export {
  // views of one game
  describeMachine,
  machineStatus,
  describePorts,
  ladderView,
  machineIo,
  networkUsage,
  connectionTiers,
  fundingRounds,
  currentRound,
  modelDesigner,
  tutorialView,
  activeTip,
  companyView,
  cashView,
  growthView,
  benchmarks,
  researchView,
  workforce,
  slowestLink,
  // views that need no game
  lineCapacity,
  describeBuildingType,
  buildingIo,
  maxRates,
  checkBlueprint,
  blueprintEffect,
  modelDesignerUnlocked,
  portsOf,
  humanName,
  ladderPosition,
  featureValue,
  hypeMultiple,
  money,
  priceOf,
  ownsUpgrade,
  upgradeSpeed,
  upgradeSupply,
  bugStorage,
  trashTakesBugs,
  bestTier,
  tierOpen,
  isUnlocked,
  unlockedTypes,
  newTutorial,
  finishedTutorial,
  nextRandom,
  // sample games
  basicLine,
  basicLineActions,
  garageLine,
  garageLineActions,
  seriesALine,
  seriesALineActions,
  bigFactory,
  // throughput
  FlowRates,
  TICKS_PER_MINUTE,
} from './views';

import CONFIG from './generated/config.json';

/** Grid positions of the sample lines' key machines, for tests and the UI. */
export const BASIC_LINE = CONFIG.BASIC_LINE;
export const GARAGE_LINE = CONFIG.GARAGE_LINE;
export const SERIES_A_LINE = CONFIG.SERIES_A_LINE;
