const cents = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
})

const round = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 0,
  maximumFractionDigits: 0,
})

const microsPerDollar = 1_000_000
const microsPerCent = 10_000

export function dollars(micros: number): string {
  return cents.format(micros / microsPerDollar)
}

export function limitDollars(micros: number): string {
  return micros % microsPerDollar === 0
    ? round.format(micros / microsPerDollar)
    : dollars(micros)
}

export function draftOf(micros: number): string {
  const inCents = Math.round(micros / microsPerCent)
  const whole = Math.floor(inCents / 100)
  const rest = inCents % 100
  return rest === 0 ? String(whole) : `${whole}.${String(rest).padStart(2, "0")}`
}

const amount = /^(\d+)(?:\.(\d{1,2}))?$/

export function microsOf(draft: string): number | undefined {
  const match = amount.exec(draft.replace(/[$,\s]/g, ""))
  if (!match) return undefined
  const micros =
    Number(match[1]) * microsPerDollar +
    Number((match[2] ?? "").padEnd(2, "0")) * microsPerCent
  return Number.isSafeInteger(micros) ? micros : undefined
}
