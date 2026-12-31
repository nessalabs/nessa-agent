import type { KnownPerson } from "../model/recipient"

export type People = {
  readonly last: (address: string) => KnownPerson | undefined
  readonly ask: (address: string) => Promise<KnownPerson>
}

export const peopleKept = 50

export function createPeople(read: People["ask"]): People {
  const asking = new Map<string, Promise<KnownPerson>>()
  const last = new Map<string, KnownPerson>()
  const readNow = async (address: string) => {
    try {
      const person = await read(address)
      last.delete(address)
      last.set(address, person)
      const [oldest] = last.keys()
      if (last.size > peopleKept && oldest !== undefined) last.delete(oldest)
      return person
    } catch (cause) {
      last.delete(address)
      throw cause
    } finally {
      asking.delete(address)
    }
  }
  return {
    last: (address) => last.get(address),
    ask: (address) => {
      const held = asking.get(address) ?? readNow(address)
      asking.set(address, held)
      return held
    },
  }
}
