import type { AwsSetupView } from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it } from "vitest"
import { awsSetupGateway } from "./aws-setup-gateway"

const setup: AwsSetupView = {
  setup: 7,
  run: 2,
  profile: "work",
  region: "eu-west-1",
  release: "1",
  step: "offering",
  changes: [],
  truncated: false,
}

function aws(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  return { gateway: awsSetupGateway({ connected: async () => calls }), asked }
}

it("names the setup and the attempt a press was made on", async () => {
  const answered = () => ({ setup })
  const { gateway, asked } = aws({
    "cloud.aws.begin": answered,
    "cloud.aws.plan": answered,
    "cloud.aws.back": answered,
    "cloud.aws.approve": answered,
    "cloud.aws.remove": answered,
    "cloud.aws.again": answered,
    "cloud.aws.close": () => ({}),
    "cloud.aws.gateway": () => ({ recorded: true }),
  })
  for (const press of [
    () => gateway.begin("work"),
    () => gateway.begin("work", "eu-west-1"),
    () => gateway.plan(setup),
    () => gateway.back(setup),
    () => gateway.approve(setup),
    () => gateway.remove(setup),
    () => gateway.again(setup),
  ])
    expect(await press()).toEqual({ ok: true, value: setup })
  expect(await gateway.served(setup)).toEqual({ ok: true, value: { recorded: true } })
  expect(await gateway.close(setup)).toEqual({ ok: true, value: undefined })
  const seen = { setup: 7, run: 2 }
  expect(asked).toEqual([
    { method: "cloud.aws.begin", params: { profile: "work" } },
    { method: "cloud.aws.begin", params: { profile: "work", region: "eu-west-1" } },
    { method: "cloud.aws.plan", params: seen },
    { method: "cloud.aws.back", params: seen },
    { method: "cloud.aws.approve", params: seen },
    { method: "cloud.aws.remove", params: seen },
    { method: "cloud.aws.again", params: seen },
    { method: "cloud.aws.gateway", params: { setup: 7 } },
    { method: "cloud.aws.close", params: { setup: 7 } },
  ])
})

it("reads the profiles on the gateway's computer", async () => {
  const read = {
    profiles: [{ name: "work", kind: "singleSignOn" as const }],
    truncated: false,
  }
  const { gateway } = aws({ "cloud.aws.profiles": () => read })
  expect(await gateway.profiles()).toEqual({ ok: true, value: read })
})

it("reads no open setup as none", async () => {
  const { gateway } = aws({ "cloud.aws.read": () => ({}) })
  expect(await gateway.read()).toEqual({ ok: true, value: undefined })
})

it("keeps a refusal the page has words for, and calls anything else unanswered", async () => {
  const failing = (error: () => Error) =>
    aws({
      "cloud.aws.approve": () => {
        throw error()
      },
    }).gateway.approve(setup)
  expect(await failing(() => refusing("aws_denied"))).toEqual({
    ok: false,
    refusal: "aws_denied",
  })
  expect(await failing(() => refusing("overloaded"))).toEqual({ ok: false })
  expect(await failing(losing)).toEqual({ ok: false })
})
