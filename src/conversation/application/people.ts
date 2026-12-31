import type { KnownPerson } from "../model/recipient"

export type People = (address: string) => Promise<KnownPerson>

export const peopleKept = 50

export function createPeople(read: People): People {
  const kept = new Map<string, Promise<KnownPerson>>()
  return (address) => {
    const held = kept.get(address)
    if (held) return held
    const asking = read(address)
    kept.set(address, asking)
    asking.catch(() => {
      if (kept.get(address) === asking) kept.delete(address)
    })
    const [oldest] = kept.keys()
    if (kept.size > peopleKept && oldest !== undefined) kept.delete(oldest)
    return asking
  }
}
