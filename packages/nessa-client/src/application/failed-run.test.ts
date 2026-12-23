import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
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
