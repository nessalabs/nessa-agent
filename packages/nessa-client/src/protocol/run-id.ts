const LETTERS = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
const LENGTH = 12

/** An id for one piece of work, the same here, in the gateway and in Nessa's cloud. */
export function newRunId(
  random: Uint8Array = globalThis.crypto.getRandomValues(new Uint8Array(LENGTH)),
): string {
  return Array.from(random, (byte) => LETTERS[byte % LETTERS.length]).join("")
}
