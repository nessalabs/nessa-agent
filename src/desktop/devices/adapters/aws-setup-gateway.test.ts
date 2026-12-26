import type { AwsSetupView, AwsSignInView } from "@nessa/client/internal"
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
  made: [],
  undoing: false,
  truncated: false,
}

function aws(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  const opened: string[] = []
  const gateway = awsSetupGateway({
    connected: async () => calls,
    timeZone: "America/Vancouver",
    openInBrowser: (url) => opened.push(url),
  })
  return { gateway, asked, opened }
}

it("spec_awssign_002_names the sign-in a press was made on, and each press", async () => {
  const signIn: AwsSignInView = { attempt: 4, step: "waiting" }
  const answered = () => ({ signIn })
  const { gateway, asked, opened } = aws({
    "awsSignIn.begin": answered,
    "awsSignIn.renew": answered,
    "awsSignIn.answer": answered,
    "awsSignIn.cancel": answered,
    "awsSignIn.get": () => ({}),
  })
  const { signIn: browser } = gateway
  for (const press of [
    () => browser.begin("us-west-2"),
    () => browser.begin("us-west-2", "example.awsapps.com/start"),
    () => browser.renew("work"),
    () => browser.choose(signIn, "000000000000"),
    () => browser.choose(signIn, "000000000000", "Admin"),
    () => browser.cancel(signIn),
  ])
    expect(await press()).toEqual({ ok: true, value: signIn })
  expect(await browser.read()).toEqual({ ok: true, value: undefined })
  browser.open("https://signin.example.com")
  expect(opened).toEqual(["https://signin.example.com"])
  const requestId = expect.any(String)
  const region = "us-west-2"
  const account = "000000000000"
  expect(asked.slice(0, -1)).toEqual([
    { method: "awsSignIn.begin", params: { requestId, region } },
    {
      method: "awsSignIn.begin",
      params: { requestId, region, startUrl: "example.awsapps.com/start" },
    },
    { method: "awsSignIn.renew", params: { requestId, profile: "work" } },
    { method: "awsSignIn.answer", params: { requestId, attempt: 4, account } },
    {
      method: "awsSignIn.answer",
      params: { requestId, attempt: 4, account, role: "Admin" },
    },
    { method: "awsSignIn.cancel", params: { requestId, attempt: 4 } },
  ])
})

const sizes = {
  gateway: "t3.large",
  database: "db.t4g.small",
  twoZones: true,
} as const

const form = { gatewayAddress: "team.example.com", adminEmail: "a@b.co", sizes }

it("names the setup and the attempt a press was made on", async () => {
  const answered = () => ({ setup })
  const { gateway, asked } = aws({
    "awsSetup.begin": answered,
    "awsSetup.plan": answered,
    "awsSetup.goBack": answered,
    "awsSetup.approve": answered,
    "awsSetup.delete": answered,
    "awsSetup.retry": answered,
    "awsSetup.close": () => ({}),
    "awsSetup.getGateway": () => ({ recorded: true }),
  })
  for (const press of [
    () => gateway.begin("work"),
    () => gateway.begin("work", "eu-west-1"),
    () => gateway.plan(setup),
    () => gateway.plan(setup, form),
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
    { method: "awsSetup.begin", params: { profile: "work" } },
    { method: "awsSetup.begin", params: { profile: "work", region: "eu-west-1" } },
    { method: "awsSetup.plan", params: seen },
    { method: "awsSetup.plan", params: { ...seen, form } },
    { method: "awsSetup.goBack", params: seen },
    { method: "awsSetup.approve", params: seen },
    { method: "awsSetup.delete", params: seen },
    { method: "awsSetup.retry", params: seen },
    { method: "awsSetup.getGateway", params: { setup: 7 } },
    { method: "awsSetup.close", params: { setup: 7 } },
  ])
})

it("spec_awsdep_020_asks for the file with the sizes picked, or as it is written", async () => {
  const { gateway, asked } = aws({
    "awsSetup.getTemplate": () => ({ template: "{}" }),
  })
  expect(await gateway.template()).toEqual({ ok: true, value: "{}" })
  expect(await gateway.template(sizes)).toEqual({ ok: true, value: "{}" })
  expect(asked).toEqual([
    { method: "awsSetup.getTemplate", params: {} },
    { method: "awsSetup.getTemplate", params: { sizes } },
  ])
})

it("reads the profiles on the gateway's computer", async () => {
  const read = {
    items: [{ name: "work", kind: "singleSignOn" as const }],
    truncated: false,
    regions: [{ id: "us-west-2", name: "Oregon" }],
  }
  const { gateway } = aws({ "awsSetup.listProfiles": () => read })
  expect(await gateway.profiles()).toEqual({ ok: true, value: read })
})

it("reads no open setup as none", async () => {
  const { gateway } = aws({ "awsSetup.get": () => ({}) })
  expect(await gateway.read()).toEqual({ ok: true, value: undefined })
})

it("keeps a refusal the page has words for, and calls anything else unanswered", async () => {
  const failing = (error: () => Error) =>
    aws({
      "awsSetup.approve": () => {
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
