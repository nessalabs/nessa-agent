import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { AwsSetupView } from "../generated/product.js"
import { awsSetupRefusal, createAwsSetupApi } from "./aws-setup-api.js"

const view: AwsSetupView = {
  setup: 4,
  run: 2,
  profile: "team",
  region: "eu-west-1",
  release: "1.2.0",
  step: "shown",
  offer: "create",
  changes: [],
  truncated: false,
}

function recording(reply: unknown) {
  const asked: unknown[] = []
  const api = createAwsSetupApi({
    request: async (method: string, params: unknown) => {
      asked.push([method, params])
      return method === "cloud.aws.close" ? {} : reply
    },
  } as never)
  return { api, asked }
}

describe("AWS setup", () => {
  it("opens a setup for a profile and reads the open one", async () => {
    const { api, asked } = recording({ setup: view })
    expect(await api.begin("team")).toEqual(view)
    expect(await api.begin("team", "us-east-1")).toEqual(view)
    expect(await api.read()).toEqual(view)
    expect(asked).toEqual([
      ["cloud.aws.begin", { profile: "team" }],
      ["cloud.aws.begin", { profile: "team", region: "us-east-1" }],
      ["cloud.aws.read", {}],
    ])
  })

  it("asks where the gateway of the open setup answers", async () => {
    const { api, asked } = recording({
      origin: "https://team.example.com",
      recorded: true,
    })
    expect(await api.gateway(view)).toEqual({
      origin: "https://team.example.com",
      recorded: true,
    })
    expect(asked).toEqual([["cloud.aws.gateway", { setup: 4 }]])
    expect(await recording({ recorded: false }).api.gateway(view)).toEqual({
      recorded: false,
    })
    const unpointed = {
      origin: "https://team.example.com",
      pointAt: "203.0.113.10",
      recorded: false,
    }
    expect(await recording(unpointed).api.gateway(view)).toEqual(unpointed)
  })

  it("reads no setup when none is open", async () => {
    const { api } = recording({})
    expect(await api.read()).toBeUndefined()
  })

  it("sends every press with the setup and the attempt it was made on", async () => {
    const { api, asked } = recording({ setup: view })
    const form = { gatewayAddress: "team.example.com", adminEmail: "a@example.com" }
    await api.plan(view, form)
    await api.plan(view)
    await api.back(view)
    await api.approve(view)
    await api.remove(view)
    await api.again(view)
    await api.close(view)
    const at = { setup: 4, run: 2 }
    expect(asked).toEqual([
      ["cloud.aws.plan", { ...at, form }],
      ["cloud.aws.plan", at],
      ["cloud.aws.back", at],
      ["cloud.aws.approve", at],
      ["cloud.aws.remove", at],
      ["cloud.aws.again", at],
      ["cloud.aws.close", { setup: 4 }],
    ])
  })

  it("names a refusal this build knows and no other", () => {
    expect(awsSetupRefusal(new NessaRpcError("aws_setup_moved_on", "moved"))).toBe(
      "aws_setup_moved_on",
    )
    expect(awsSetupRefusal(new NessaRpcError("something_else", "x"))).toBeUndefined()
    expect(awsSetupRefusal(new Error("aws_denied"))).toBeUndefined()
  })
})
