export interface Glide {
  readonly ms: number
  readonly least: number
  readonly at: (done: number) => number
}

export const folds: Glide = { ms: 520, least: 12, at: (done) => 1 - (1 - done) ** 3 }
export const slides: Glide = { ...folds, ms: 280 }
export const turns: Glide = {
  ms: 320,
  least: 12,
  at: (done) => (done < 0.5 ? 8 * done ** 4 : 1 - (2 - 2 * done) ** 4 / 2),
}
export const dims: Glide = { ms: 240, least: 0, at: (done) => 1 - (1 - done) ** 3 }

export function glidingAt(
  { ms, at }: Glide,
  from: number,
  to: number,
  passedMs: number,
): number {
  const done = Math.min(1, Math.max(0, passedMs / ms))
  return done === 1 ? to : from + (to - from) * at(done)
}

export const isJump = ({ least }: Glide, from: number, to: number) =>
  Math.abs(to - from) > least
