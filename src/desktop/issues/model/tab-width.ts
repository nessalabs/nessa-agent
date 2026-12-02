export const tabWidth = { widest: 200, narrowest: 104, gap: 3, spare: 24 } as const

export function fitWidth(room: number, count: number): number {
  if (count <= 0) return tabWidth.widest
  const each = Math.floor((room - tabWidth.gap * (count - 1)) / count)
  return Math.max(tabWidth.narrowest, Math.min(tabWidth.widest, each))
}

export function shownWidth(fit: number, held: number | null): number {
  return held === null ? fit : Math.min(held, fit)
}

export interface Closing {
  readonly drawn: number
  readonly count: number
  readonly last: boolean
}

export function heldAfterClose({ drawn, count, last }: Closing): number | null {
  const left = count - 1
  if (left <= 2) return null
  if (!last) return drawn
  return Math.floor((count * drawn + tabWidth.gap) / left)
}
