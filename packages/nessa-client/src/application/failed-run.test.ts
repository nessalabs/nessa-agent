import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { failedRun, outageEndings } from "./failed-run.js"
import { NessaRpcError } from "../ports/rpc-error.js"

const RUN = "7K2MQ4RT9XWB"
const refused = (code: string) => new NessaRpcError(code, "raw", undefined, RUN)

it("[DEVRUN-008|test|outages-only] names the run of an outage and of a lost answer, never of a refusal", () => {
  expect(failedRun(new RetryableConnectError("lost", RUN))).toBe(RUN)
  for (const code of ["internal_error", "nessa_cloud_upstream_unavailable", "timeout"])
    expect(failedRun(refused(code))).toBe(RUN)
  for (const code of ["forbidden", "unauthorized", "unknown_method", "vault_locked"])
    expect(failedRun(refused(code))).toBeUndefined()
  expect(failedRun(new Error("other"))).toBeUndefined()
})

it("[DEVRUN-008|test|outages-only] reads the same runs from a grouped call's failure", () => {
  const ended = (code: string) =>
    new Refusal("nessaCloud.signIn", code, "no", {
      message: "raw",
      listed: true,
      runId: RUN,
      cause: refused(code),
    })
  const failed = (reason: "timed_out" | "lost") =>
    new CallFailed("nessaCloud.signIn", reason, "unknown", { runId: RUN })
  expect(failedRun(ended("nessa_cloud_audit_unavailable"))).toBe(RUN)
  expect(failedRun(ended("vault_locked"))).toBeUndefined()
  expect(failedRun(failed("timed_out"))).toBe(RUN)
  expect(failedRun(failed("lost"))).toBeUndefined()
})

it("[DEVRUN-008|test|same-outages] calls the same answers outages as the gateway that records them", () => {
  const gateway = readFileSync(
    new URL(
      "../../../../crates/nessa-gateway/src/product/request_runs.rs",
      import.meta.url,
    ),
    "utf8",
  )
  const list = /const OUTAGES: [^=]*= \[([^\]]*)\]/.exec(gateway)?.[1] ?? ""
  expect([...list.matchAll(/"(\w+)"/g)].map((each) => each[1])).toEqual([
    ...outageEndings,
  ])
})
