import type { PersonKeyRequest } from "../../../../host"
import type { PersonKeys } from "../../application/kept"

const LONGEST_MS = 2_000

export function hostPersonKeys(
  ask: (request: PersonKeyRequest) => Promise<unknown>,
  after: (ms: number, run: () => void) => () => void,
): PersonKeys {
  const held = new Map<string, string | undefined>()
  const turns = new Map<string, Promise<unknown>>()

  const inTurn = <T>(gateway: string, run: () => Promise<T>): Promise<T> => {
    const turn = (turns.get(gateway) ?? Promise.resolve()).then(run, run)
    turns.set(gateway, turn)
    return new Promise((resolve, reject) => {
      const stop = after(LONGEST_MS, () => reject(new Error("The keychain is stuck")))
      turn.then(resolve, reject).finally(stop)
    })
  }

  const read = async (gateway: string) => {
    if (held.has(gateway)) return held.get(gateway)
    const answer = await ask({ operation: "read", gateway })
    const text = typeof answer === "string" ? answer : undefined
    held.set(gateway, text)
    return text
  }

  return {
    read: async (gateway) => {
      try {
        const text = await inTurn(gateway, () => read(gateway))
        return text === undefined ? undefined : bytesOf(text)
      } catch (cause) {
        console.error("The key for kept documents could not be read", cause)
        return undefined
      }
    },
    keep: async (gateway, key) => {
      const text = textOf(key)
      try {
        return await inTurn(gateway, async () => {
          if ((await read(gateway).catch(() => undefined)) === text) return true
          held.delete(gateway)
          const kept = await ask({ operation: "keep", gateway, key: text })
          if (kept === true) held.set(gateway, text)
          return kept === true
        })
      } catch (cause) {
        console.error("The key for kept documents could not be kept", cause)
        return false
      }
    },
    forget: (gateway) =>
      inTurn(gateway, async () => {
        held.delete(gateway)
        await ask({ operation: "forget", gateway })
        held.set(gateway, undefined)
      }),
  }
}

function textOf(bytes: Uint8Array): string {
  return btoa(String.fromCharCode(...bytes))
}

function bytesOf(text: string): Uint8Array {
  return Uint8Array.from(atob(text), (one) => one.charCodeAt(0))
}
