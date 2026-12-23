const LETTERS = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
export const RUN_ID_BYTES = 12

export function runIdFrom(random: Uint8Array): string {
  return Array.from(random, (byte) => LETTERS[byte % LETTERS.length]).join("")
}

export function errorCode(runId: string): string {
  return runId.replace(/(.{4})(?=.)/g, "$1-")
}
