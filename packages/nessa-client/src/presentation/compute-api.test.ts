import { expect, it, vi } from "vitest"

import { ComputeRefusalCode, NessaComputeError } from "../application/compute-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { createComputeApi } from "./compute-api.js"

const place = { cloud: "lambda", group: "g", machine: 0 } as const
const group = { group: "g", ready: false, machines: [], complete: true }

it("[COMPUTE-017|test|every-call-carries-its-params] names each method and reads its answer", async () => {
  const accounts = {
    accounts: [{ cloud: "modal", connected: true, endsMachinesItself: true }],
    complete: true,
  }
  const prices = {
    checkedOn: "2026-12-23",
    complete: true,
    prices: [{ cloud: "boat", shape: "small", gpus: 0, microsPerHour: 18_000 }],
  }
  const answers: Record<string, unknown> = {
    "compute.accounts": accounts,
    "compute.connect": accounts,
    "compute.disconnect": accounts,
    "compute.offers": { offers: [{ shape: "cpu", gpus: 0 }], complete: true },
    "compute.prices": prices,
    "compute.groups": { groups: [], complete: true },
    "compute.group": group,
    "compute.start": group,
    "compute.stop": { stopped: 2 },
    "compute.addresses": {
      addresses: [{ machine: 0, address: "10.0.0.1" }],
      complete: true,
    },
    "compute.run": { code: 0, stdout: "aGk=", stderr: "", cut: false },
    "compute.startJob": {},
    "compute.readJob": { state: "running", output: "", outputBytes: 0 },
    "compute.stopJob": {},
  }
  const request = vi.fn(async (method: string, params: unknown, deadline?: unknown) => {
    void params
    void deadline
    return answers[method]
  })
  const api = createComputeApi({ request })
  const cloud = { cloud: "modal" } as const
  const named = { cloud: "modal", group: "g" } as const
  const key = { ...cloud, keyId: "id", key: "secret" }
  const start = { ...named, size: 2, shape: "cpu", seconds: 60 }
  const run = { ...place, script: "echo hi", seconds: 30 }
  const job = { ...place, job: "train" }
  expect(await api.accounts()).toEqual(accounts)
  await api.connect(key)
  await api.disconnect(cloud)
  await api.offers(cloud)
  expect(await api.prices()).toEqual(prices)
  await api.groups(cloud)
  await api.group(named)
  expect(await api.start(start)).toEqual(group)
  expect((await api.stop(named)).stopped).toBe(2)
  await api.addresses(named)
  expect((await api.run(run)).stdout).toBe("aGk=")
  expect(await api.startJob({ ...job, script: "x" })).toBeUndefined()
  await api.readJob({ ...job, from: 5 })
  expect(await api.stopJob(job)).toBeUndefined()
  expect(request.mock.calls.map(([method, params]) => [method, params])).toEqual([
    ["compute.accounts", {}],
    ["compute.connect", key],
    ["compute.disconnect", cloud],
    ["compute.offers", cloud],
    ["compute.prices", {}],
    ["compute.groups", cloud],
    ["compute.group", named],
    ["compute.start", start],
    ["compute.stop", named],
    ["compute.addresses", named],
    ["compute.run", run],
    ["compute.startJob", { ...job, script: "x" }],
    ["compute.readJob", { ...job, from: 5 }],
    ["compute.stopJob", job],
  ])
})

it("[COMPUTE-017|test|a-refusal-keeps-its-code-and-reason] tells a refusal from no answer", async () => {
  const failing = (cause: unknown) =>
    createComputeApi({ request: () => Promise.reject(cause) })
      .stop({ cloud: "lambda", group: "g" })
      .catch((error: unknown) => error as NessaComputeError)
  const refused = await failing(
    new NessaRpcError("compute_uncertain", "compute_uncertain", { reason: "it was cut" }),
  )
  expect(refused).toMatchObject({
    refusal: ComputeRefusalCode.ComputeUncertain,
    reason: "it was cut",
    method: "compute.stop",
  })
  expect((refused as Error).message).toBe(
    "compute.stop was refused (compute_uncertain): it was cut",
  )
  for (const details of [undefined, null, "why", {}, { reason: 1 }, { reason: "" }])
    expect(
      await failing(new NessaRpcError("compute_uncertain", "compute_uncertain", details)),
    ).toMatchObject({
      reason: undefined,
      message: "compute.stop was refused (compute_uncertain)",
    })
  expect(await failing(new Error("closed"))).toMatchObject({ refusal: undefined })
  expect(await failing(new NessaRpcError("new_code", "x"))).toMatchObject({
    refusal: undefined,
  })
})
