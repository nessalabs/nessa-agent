import type { Cloud, Machine } from "./machines.ts"

export type Price = {
  readonly cloud: Cloud
  readonly shape: string
  readonly microsPerHour: number
  readonly gpu?: string
  readonly gpus?: number
  readonly cpus?: number
  readonly memoryGib?: number
}

export type PriceList = { readonly checkedOn: string; readonly prices: readonly Price[] }

export type PriceChange = {
  readonly cloud: Cloud
  readonly shape: string
  readonly dollarsPerHour: number
}

const MICROS = 1_000_000
const HOUR_MS = 3_600_000

export function pricesWith(
  released: PriceList,
  changes: readonly PriceChange[],
): PriceList {
  const same =
    ({ cloud, shape }: { readonly cloud: Cloud; readonly shape: string }) =>
    (other: { readonly cloud: Cloud; readonly shape: string }) =>
      other.cloud === cloud && other.shape === shape
  return {
    ...released,
    prices: released.prices.map((price) => {
      const change = changes.findLast(same(price))
      return change
        ? { ...price, microsPerHour: Math.round(change.dollarsPerHour * MICROS) }
        : price
    }),
  }
}

export function wouldHaveCost(
  machines: readonly Machine[],
  { prices }: PriceList,
  nowMs: number,
): { readonly dollars: number; readonly withoutAPrice: number } {
  let micros = 0
  let withoutAPrice = 0
  for (const machine of machines) {
    const price = prices.find(
      ({ cloud, shape }) => cloud === machine.cloud && shape === machine.shape,
    )
    if (price === undefined) {
      withoutAPrice += 1
      continue
    }
    const until = Math.min(nowMs, machine.endsAtMs ?? Infinity)
    micros += (price.microsPerHour * (until - machine.madeAtMs)) / HOUR_MS
  }
  return { dollars: micros / MICROS, withoutAPrice }
}
