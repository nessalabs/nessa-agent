const LETTERS = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
const LENGTH = 12

export function newRunId(
  random: Uint8Array = globalThis.crypto.getRandomValues(new Uint8Array(LENGTH)),
): string {
  return Array.from(random, (byte) => LETTERS[byte % LETTERS.length]).join("")
}

export function errorCode(runId: string): string {
  return runId.replace(/(.{4})(?=.)/g, "$1-")
}
