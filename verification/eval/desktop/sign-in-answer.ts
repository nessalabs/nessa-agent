import { sealTo } from "./hpke.ts"

export type SignInAsked = {
  readonly device: string
  readonly state: string
  readonly sealing: string
}

function bound(fields: readonly string[]): Buffer {
  return Buffer.concat(
    fields.flatMap((field) => {
      const text = Buffer.from(field, "utf8")
      const length = Buffer.alloc(8)
      length.writeBigUInt64BE(BigInt(text.length), 0)
      return [length, text]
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
  const [device, state, sealing] = [named("device"), named("state"), named("sealing")]
  const back = new URL(named("redirect_uri"))
  back.searchParams.set("state", state)
  back.searchParams.set(
    "bundle",
    lockSignIn({ device, state, sealing }, JSON.stringify(answer)),
  )
  return back.toString()
}
