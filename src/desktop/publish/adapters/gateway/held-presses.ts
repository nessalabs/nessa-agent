import { CloudRefused } from "../../../cloud/model/refusal"

const mostPresses = 64

export type HeldPresses<Call> = (
  requestId: string,
  asked: object,
  prepare: () => Promise<Call>,
) => Promise<Call>

export function heldPresses<Call>(): HeldPresses<Call> {
  const presses = new Map<string, { readonly asked: string; readonly call: Call }>()
  return async (requestId, wanted, prepare) => {
    const asked = JSON.stringify(wanted)
    const held = presses.get(requestId)
    if (held?.asked === asked) return held.call
    if (held) throw new CloudRefused({ kind: "not_allowed" })
    const call = await prepare()
    const [oldest] = presses.keys()
    if (presses.size >= mostPresses && oldest !== undefined) presses.delete(oldest)
    presses.set(requestId, { asked, call })
    return call
  }
}
