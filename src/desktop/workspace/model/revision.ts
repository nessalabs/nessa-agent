export interface Revised {
  readonly revision: number
}

export function supersedes(incoming: Revised, held: Revised | undefined): boolean {
  return held === undefined || incoming.revision > held.revision
}

export function fromSource(incoming: Revised): boolean {
  return Number.isSafeInteger(incoming.revision) && incoming.revision >= 1
}

export function knownToSource(held: Revised): boolean {
  return held.revision > 0
}
