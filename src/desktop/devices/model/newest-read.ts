export interface NewestRead {
  ask(): number
  take(turn: number): boolean
}

export function newestRead(): NewestRead {
  let asked = 0
  let taken = 0
  return {
    ask: () => ++asked,
    take(turn) {
      if (turn < taken) return false
      taken = turn
      return true
    },
  }
}
