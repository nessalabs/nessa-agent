import { expect, it } from "vitest"
import { ComputeErrorCode } from "../generated/product.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { answeringClient, losing, refusing } from "../entrances/testing.js"
import { refusalCode } from "./refusal-code.js"
import { computeReason } from "./refusals.js"

const stopped = (error: Error) =>
  answeringClient({ "computeGroups.stop": () => Promise.reject(error) })
    .calls.machines.stopComputeGroup({ cloud: "lambda", group: "g" })
    .catch((refused: unknown) => refused)

it("[COMPUTE-017|test|a-refusal-keeps-its-code-and-reason] tells a refusal from no answer", async () => {
  const code = ComputeErrorCode.ComputeUncertain
  const refused = await stopped(refusing(code, { details: { reason: "it was cut" } }))
  expect(refusalCode(refused)).toBe(code)
  expect(computeReason(refused)).toBe("it was cut")
  for (const details of [undefined, null, "why", {}, { reason: 1 }, { reason: "" }])
    expect(computeReason(new NessaRpcError(code, code, details))).toBeUndefined()
  const unanswered = await stopped(losing())
  expect(refusalCode(unanswered)).toBeUndefined()
  expect(computeReason(unanswered)).toBeUndefined()
})
