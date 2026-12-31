const compact = new Intl.NumberFormat("en", {
  notation: "compact",
  maximumFractionDigits: 1,
})
const whole = new Intl.NumberFormat("en")

export const wholeLabel = (value: number): string => whole.format(value)

export function countLabel(value: number): string {
  return value < 1000 ? whole.format(value) : compact.format(value)
}

export function plural(value: number, one: string, many = `${one}s`): string {
  return `${countLabel(value)} ${value === 1 ? one : many}`
}
