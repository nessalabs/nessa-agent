import type { PersonKeyRequest } from "../../../../host"
import type { PersonKeys } from "../../application/kept"

const LONGEST_MS = 2_000

export function hostPersonKeys(
  ask: (request: PersonKeyRequest) => Promise<unknown>,
  after: (ms: number, run: () => void) => () => void,
): PersonKeys {
  const held = new Map<string, Promise<string | undefined>>()
  const turns = new Map<string, Promise<unknown>>()

  const inTurn = <T>(gateway: string, run: () => Promise<T>): Promise<T> => {
    const turn = (turns.get(gateway) ?? Promise.resolve()).then(run, run)
    turns.set(gateway, turn)
    return turn
  }

  const inTime = <T>(asked: Promise<T>): Promise<T> =>
    new Promise((resolve, reject) => {
      const stop = after(LONGEST_MS, () => reject(new Error("The keychain is stuck")))
      asked.then(resolve, reject).finally(stop)
    })

  const read = (gateway: string) => {
    const known = held.get(gateway)
    if (known !== undefined) return known
    const asked = inTime(ask({ operation: "read", gateway }))
      .then((answer) => (typeof answer === "string" ? answer : undefined))
      .catch((cause: unknown) => {
        held.delete(gateway)
        console.error("The key for kept documents could not be read", cause)
        return undefined
      })
    held.set(gateway, asked)
    return asked
  }

  return {
    read: (gateway) =>
      inTurn(gateway, async () => {
        const text = await read(gateway)
        return text === undefined ? undefined : bytesOf(text)
      }),
    keep: (gateway, key) =>
      inTurn(gateway, async () => {
        const text = textOf(key)
        if ((await read(gateway)) === text) return true
        held.delete(gateway)
        try {
          const kept = await inTime(ask({ operation: "keep", gateway, key: text }))
          if (kept !== true) return false
        } catch (cause) {
          console.error("The key for kept documents could not be kept", cause)
          return false
        }
        held.set(gateway, Promise.resolve(text))
        return true
      }),
    forget: (gateway) =>
      inTurn(gateway, async () => {
        held.set(gateway, Promise.resolve(undefined))
        await inTime(ask({ operation: "forget", gateway }))
      }),
  }
}

function textOf(bytes: Uint8Array): string {
  return btoa(String.fromCharCode(...bytes))
}

function bytesOf(text: string): Uint8Array {
  return Uint8Array.from(atob(text), (one) => one.charCodeAt(0))
}
