import { expect, it } from "vitest"
import type {
  AccountKeyChange,
  AccountKeyStanding,
  CloudRefusal,
  HeldChange,
  KeyDevice,
  KeyRequest,
} from "../../cloud"
import { inRun, mayHaveHappened, runOf } from "../../cloud/model/refusal"
import { answerView } from "./approving"
import { computersView } from "./computers"
import { makingText, makingView } from "./making"
import { newSession, openingView } from "./opening"
import { newCodeView, replacedView } from "./replaced"
import { whoCanUnlock } from "./who-can-unlock"

const request: KeyRequest = {
  requestId: "r",
  name: "Studio",
  number: "418207",
  at: 0,
  until: 1,
}
const waiting = {
  kind: "waiting",
  version: 1,
  requestId: "r",
  devices: ["MacBook Pro"],
  confirmed: false,
  until: 1,
} as const
const standings: readonly (AccountKeyStanding | undefined)[] = [
  undefined,
  { kind: "none" },
  { kind: "locked", version: 1, devices: [] },
  waiting,
  { ...waiting, number: "418207" },
  { kind: "replaced", version: 2 },
  { kind: "open", servers: "only_me", requests: [], codeWaits: true },
  { kind: "open", servers: "changing", requests: [request] },
]
const device: KeyDevice = {
  deviceId: "d",
  name: "Studio",
  kind: "computer",
  here: false,
  opens: true,
  signedIn: true,
}
const computer = { ...device, label: "Studio" }
const kinds = [
  { kind: "unanswered" },
  { kind: "malformed" },
  { kind: "unavailable" },
  { kind: "offline" },
  { kind: "gone" },
  { kind: "wrong_code" },
  { kind: "recovery_code_needed" },
  { kind: "recovery_code_missing" },
] as const
const inRunOf = (run: string): readonly CloudRefusal[] =>
  kinds.map((refusal) => inRun(refusal, run))
const asked: readonly AccountKeyChange[] = [
  { kind: "stop_servers" },
  { kind: "stop_asking" },
  { kind: "confirm", requestId: "r", number: "418207" },
  { kind: "approve", requestId: "r", number: "418207" },
  { kind: "create" },
  { kind: "accept_replaced", version: 1 },
  { kind: "accept_replaced", version: 2 },
  { kind: "replace_code", old: "lost" },
  { kind: "remove_device", deviceId: "d", code: "x" },
]
const changes: readonly HeldChange<AccountKeyChange>[] = [
  { kind: "none" },
  ...asked.flatMap((change) => [
    { kind: "sending" as const, id: "1", change, again: false },
    { kind: "confirming" as const, id: "1", change },
    ...inRunOf("CHANGE").map((refusal) => ({
      kind: "unsure" as const,
      id: "1",
      change,
      refusal,
    })),
    ...inRunOf("CHANGE")
      .filter((refusal) => !mayHaveHappened(refusal))
      .map((refusal) => ({ kind: "refused" as const, id: "1", change, refusal })),
  ]),
]

interface Told {
  readonly kind?: string
  readonly text?: string | undefined
  readonly alert?: string | undefined
  readonly runId?: string | undefined
}

it("[DEVRUN-008|property|account-key] tells a code with every outage, and with nothing else", () => {
  let codes = 0
  const check = (view: Told) => {
    const said = view.text ?? view.alert ?? ""
    expect(view.runId !== undefined).toBe(said.includes("Nessa Cloud didn’t answer."))
    if (view.runId !== undefined) codes += 1
  }
  for (const refusal of [undefined, ...inRunOf("READ")])
    for (const change of changes) {
      for (const value of standings) {
        const heard = { value, refusal }
        check(whoCanUnlock(heard, change))
        for (const code of ["unasked", "asked", "made"] as const)
          for (const sent of [true, false])
            for (const vaultHere of [true, false]) {
              const view = makingView(
                heard,
                change,
                { nessaHelps: false, told: true, sent, code },
                { opening: false, vaultHere },
              )
              if (view.kind === "problem")
                check({ text: makingText(view.refusal), runId: runOf(view.refusal) })
            }
        for (const step of ["ask", "code", "lost"] as const)
          for (const ended of [true, false])
            for (const vaultHere of [true, false]) {
              const view = openingView(
                heard,
                change,
                step,
                { ...newSession, ended },
                vaultHere,
              )
              if (view.kind !== "make_code") check(view)
            }
        for (const step of ["ask", "code"] as const)
          check(replacedView(heard, change, step))
        for (const step of ["old_code", "lost"] as const)
          check(newCodeView(heard, change, step))
      }
      check(answerView(request, change, refusal))
      for (const value of [undefined, [device], []])
        for (const removing of [undefined, computer])
          check(computersView({ value, refusal }, change, removing))
    }
  expect(codes).toBeGreaterThan(0)
})
