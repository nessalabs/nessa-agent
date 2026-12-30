import { expect, it } from "vitest"
import { GithubRefusalCode, type GithubConnection } from "@nessa/client/internal"
import { answeringClient, losing, refusing } from "@nessa/client/testing"
import { githubGateway } from "./github-gateway"

const installUrl = "https://github.com/apps/nessa-agent/installations/new"

function over(answer: () => GithubConnection) {
  const { calls, asked } = answeringClient({
    "github.getStatus": answer,
    "github.connect": answer,
    "github.cancelConnect": answer,
    "github.disconnect": answer,
    "github.setLiveEvents": answer,
  })
  return Object.assign(githubGateway({ connected: async () => calls }), { asked })
}

it("names each state the gateway answers", async () => {
  const connecting = over(() => ({
    state: "connecting",
    code: {
      userCode: "WDJB-MJHT",
      verificationUri: "https://github.com/login/device",
      expiresInSeconds: 899,
    },
    installUrl,
  }))
  expect(await connecting.connect()).toEqual({
    ok: true,
    view: {
      kind: "connecting",
      userCode: "WDJB-MJHT",
      verificationUri: "https://github.com/login/device",
      expiresInSeconds: 899,
      installUrl,
    },
  })
  const connected = over(() => ({
    state: "connected",
    account: { id: 7, login: "octo" },
    installUrl,
  }))
  expect(await connected.read()).toEqual({
    ok: true,
    view: { kind: "connected", accountId: 7, login: "octo", installUrl },
  })
  const ended = over(() => ({ state: "signed_out", last: "denied", installUrl }))
  expect(await ended.read()).toEqual({
    ok: true,
    view: { kind: "signedOut", ended: "The sign-in was declined on GitHub.", installUrl },
  })
  const unrecorded = over(() => ({
    state: "signed_out",
    last: "denied",
    unrecorded: true,
    installUrl,
  }))
  expect(await unrecorded.read()).toEqual({
    ok: true,
    view: {
      kind: "signedOut",
      ended:
        "The sign-in was declined on GitHub. Nessa couldn't record this in its audit log.",
      installUrl,
    },
  })
})

it("says when a sign-out, or a failed one, is not on record", async () => {
  const kept = over(() => ({
    state: "connected",
    account: { id: 7, login: "octo" },
    unrecorded: true,
    installUrl,
  }))
  expect(await kept.read()).toEqual({
    ok: true,
    view: {
      kind: "connected",
      accountId: 7,
      login: "octo",
      unrecorded: "Nessa couldn't record this in its audit log.",
      installUrl,
    },
  })
  const gone = over(() => ({ state: "signed_out", unrecorded: true, installUrl }))
  expect(await gone.read()).toEqual({
    ok: true,
    view: {
      kind: "signedOut",
      ended: "Nessa couldn't record this in its audit log.",
      installUrl,
    },
  })
})

it("gives a refusal its sentence, and a lost answer one of its own", async () => {
  const refused = over(() => {
    throw refusing(GithubRefusalCode.GithubUnreachable)
  })
  expect(await refused.connect()).toEqual({
    ok: false,
    sentence: "Couldn't reach GitHub. Check the connection and try again.",
  })
  const lost = over(() => {
    throw losing()
  })
  expect(await lost.read()).toEqual({
    ok: false,
    sentence: "The gateway didn't answer. Try again.",
  })
  expect(githubGateway({ connected: () => Promise.reject(new Error("no")) }).pollMs).toBe(
    2_000,
  )
})

it("turns live events on, and says when missed events are fine", async () => {
  const gateway = over(() => ({ state: "signed_out", installUrl }))
  await gateway.liveEvents(true)
  await gateway.liveEvents(true, true)
  await gateway.cancel()
  await gateway.disconnect()
  expect(gateway.asked).toEqual([
    { method: "github.setLiveEvents", params: { enabled: true, acceptGaps: false } },
    { method: "github.setLiveEvents", params: { enabled: true, acceptGaps: true } },
    { method: "github.cancelConnect", params: {} },
    { method: "github.disconnect", params: {} },
  ])
})

it("[CHATCARD-002|unit|answered-by] tells an account under the gateway that was asked, not the one open since", async () => {
  let open = "first"
  const { calls } = answeringClient({
    "github.disconnect": () => {
      open = "second"
      return { state: "signed_out", installUrl }
    },
  })
  const told: unknown[] = []
  const gateway = githubGateway({
    connected: async () => calls,
    accounts: { gatewayId: () => open, told: (...each) => told.push(each) },
  })
  await gateway.disconnect()
  expect(told).toEqual([["first", null]])
})
