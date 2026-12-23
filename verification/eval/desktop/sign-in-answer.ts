import assert from "node:assert/strict"
import { sealTo } from "./hpke.ts"

export type SignInAsked = {
  readonly device: string
  readonly state: string
  readonly sealing: string
}

export function bound(fields: readonly (string | number | Buffer)[]): Buffer {
  return Buffer.concat(
    fields.flatMap((field) => {
      const bytes = Buffer.isBuffer(field) ? field : Buffer.from(String(field), "utf8")
      const length = Buffer.alloc(8)
      length.writeBigUInt64BE(BigInt(bytes.length), 0)
      return [length, bytes]
    }),
  )
}

export function lockSignIn(
  { device, state, sealing }: SignInAsked,
  answer: string,
  oneTimeSecret?: Buffer,
): string {
  const locked = sealTo(
    Buffer.from(sealing, "base64url"),
    {
      cipher: "aes-256-gcm",
      info: Buffer.from("nessa-key-lock/v1", "utf8"),
      additional: bound(["sign_in_answer", device, state]),
      plain: Buffer.from(answer, "utf8"),
    },
    oneTimeSecret,
  )
  return locked.toString("base64url")
}

export function returnFromSignIn(asked: URL, answer: unknown): string {
  const named = (name: string) => asked.searchParams.get(name) ?? ""
  const [device, state] = [named("device"), named("state")]
  const locked = lockSignIn(
    { device, state, sealing: named("answerSealing") },
    JSON.stringify(answer),
  )
  return `${named("returnTo")}#${new URLSearchParams({ state, answer: locked })}`
}

export async function walkThroughSignIn(url: string, signal?: AbortSignal) {
  const page = await fetch(url, { redirect: "manual", signal })
  const [back = "", said = ""] = (page.headers.get("location") ?? "").split("#")
  const body = new URLSearchParams(said)
  const answered = await fetch(back, { method: "POST", body, signal })
  assert.match(await answered.text(), /Nessa is connected to Nessa Cloud/)
}
