/**
 * Cash (Design doc: "Costs"): what buildings, automation, upgrades, pitches and training runs
 * cost, and what shipping and closing rounds bring in. People cost nothing to run (Ivan,
 * 2026-12-19). Only campaign games charge; a sandbox builds for free.
 */
import { BUILDINGS, CONNECTIONS, RESEARCH, tiersOf } from './config';
import { entityName, isMachineType } from './entities';
import type { EntityType, GameState } from './types';
import type { World } from './world';

/** Whether this game charges for things: campaign games do, sandboxes don't. */
export function charges(state: GameState): boolean {
  return !!state.campaign;
}

/** $ to build one of `type` (one cell, for belts and lines, at `tier`). */
export function priceOf(type: EntityType, tier = 0): number {
  if (isMachineType(type)) return BUILDINGS[type].price;
  return CONNECTIONS[type].price * (tiersOf(type)[tier]?.priceFactor ?? 1);
}

/** $ to start a training run. */
export function researchPrice(id: string): number {
  return RESEARCH.find((r) => r.id === id)?.price ?? 0;
}

/** "$12,345", for messages. */
export function money(n: number): string {
  return `$${Math.round(n)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ',')}`;
}

/**
 * Take `amount` from the bank for `what`. Refuses (with a warning) rather than going below zero.
 * Returns whether the payment went through; in a sandbox it always does and costs nothing.
 */
export function pay(w: World, amount: number, what: string): boolean {
  if (!charges(w.state) || amount <= 0) return true;
  const c = w.state.company;
  if (c.cash < amount) {
    w.emit('warn', `Not enough cash for ${what}: it costs ${money(amount)} and you have ${money(c.cash)}.`);
    return false;
  }
  c.cash -= amount;
  return true;
}

/** Pay for building `type` and return what the entity should remember as paid (0 in a sandbox). */
export function payToBuild(w: World, type: EntityType, tier = 0): number | null {
  const price = priceOf(type, tier);
  if (!pay(w, price, `a ${entityName(type).toLowerCase()}`)) return null;
  return charges(w.state) ? price : 0;
}

/** Put money back in the bank (a refund). */
export function refund(w: World, amount: number): void {
  if (charges(w.state) && amount > 0) w.state.company.cash += amount;
}
