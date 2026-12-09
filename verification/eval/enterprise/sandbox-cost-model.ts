export type CostRates = {
  readonly computeUsdPerSecond: number
  readonly snapshotUsdPerGb: number
}

export type WakeCostInput = {
  readonly awakeSeconds: number
  readonly snapshotBytes: number
  readonly wakes: number
}

export const DEFAULT_COST_RATES: CostRates = {
  computeUsdPerSecond: 0.000014,
  snapshotUsdPerGb: 0.023,
}

export function quantile(values: readonly number[], p: number): number {
  if (values.length === 0) return 0
  const sorted = [...values].sort((a, b) => a - b)
  const index = Math.min(sorted.length - 1, Math.max(0, Math.ceil(sorted.length * p) - 1))
  return sorted[index]!
}

export function estimateSandboxCost(
  input: WakeCostInput,
  rates: CostRates = DEFAULT_COST_RATES,
): {
  readonly computeUsd: number
  readonly storageUsd: number
  readonly totalUsd: number
} {
  const computeUsd = Math.max(0, input.awakeSeconds) * rates.computeUsdPerSecond
  const gb = Math.max(0, input.snapshotBytes) / 1_000_000_000
  const storageUsd = gb * rates.snapshotUsdPerGb
  return {
    computeUsd,
    storageUsd,
    totalUsd: computeUsd + storageUsd,
  }
}
