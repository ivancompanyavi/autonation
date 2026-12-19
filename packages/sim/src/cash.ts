/**
 * Cash (Design doc: "Costs"): what buildings, automation and training runs cost, the salaries
 * humans draw every tick, and what shipping and closing rounds bring in. Only campaign games
 * charge; a sandbox builds for free. Running out of cash never ends the game: humans keep
 * working unpaid, at tired speed, until revenue comes in again.
 */
import { BUILDINGS, CASH, CONNECTIONS, HUMANS, RESEARCH, TICKS_PER_SECOND } from './config';
import { entityName, hasHuman, isMachineType } from './entities';
import type { EntityType, GameState, MachineEntity } from './types';
import type { World } from './world';

const TICKS_PER_MINUTE = TICKS_PER_SECOND * 60;

/** Whether this game charges for things: campaign games do, sandboxes don't. */
export function charges(state: GameState): boolean {
  return !!state.campaign;
}

/** $ to build one of `type` (one cell, for belts and lines). */
export function priceOf(type: EntityType): number {
  return isMachineType(type) ? BUILDINGS[type].price : CONNECTIONS[type].price;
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
export function payToBuild(w: World, type: EntityType): number | null {
  const price = priceOf(type);
  if (!pay(w, price, `a ${entityName(type).toLowerCase()}`)) return null;
  return charges(w.state) ? price : 0;
}

/** Put money back in the bank (a refund). */
export function refund(w: World, amount: number): void {
  if (charges(w.state) && amount > 0) w.state.company.cash += amount;
}

/** $ per minute the person at `m` costs while seated (0 for machines with no human). */
export function salaryOf(m: Pick<MachineEntity, 'type' | 'approver'>): number {
  if (!hasHuman(m)) return 0;
  return (BUILDINGS[m.type].salary ?? 0) + (m.approver ? CASH.approverSalary : 0);
}

/** $ per minute all seated humans cost right now. */
export function payroll(w: World): number {
  if (!charges(w.state)) return 0;
  const seated = w.staffing().seated;
  let total = 0;
  for (const m of w.layout().machines) if (seated.has(m.id)) total += salaryOf(m);
  return total;
}

/** End of stage 5: pay this tick's share of the salaries; the bank never goes below zero. */
export function paySalaries(w: World): void {
  const perMinute = payroll(w);
  if (perMinute <= 0) return;
  const c = w.state.company;
  c.cash = Math.max(0, c.cash - perMinute / TICKS_PER_MINUTE);
}

/** Campaign with an empty bank: humans work unpaid, at tired speed. */
export function unpaid(state: GameState): boolean {
  return charges(state) && state.company.cash <= 0;
}

/** Speed cap for humans while they are unpaid. */
export const UNPAID_SPEED = HUMANS.tiredSpeed;
