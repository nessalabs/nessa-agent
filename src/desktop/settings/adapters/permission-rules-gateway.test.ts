import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it } from "vitest"
import { permissionRulesGateway } from "./permission-rules-gateway"

function over(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  return {
    gateway: permissionRulesGateway({ connected: async () => calls, newId: () => "r0" }),
    asked,
  }
}

const refused = () => {
  throw refusing("forbidden")
}

it("reads the remembered rules and names the press in a removal", async () => {
  const { gateway, asked } = over({
    "conversation.permissionRules": ({ requestId }) => ({ requestId, rules: [] }),
    "conversation.revokePermissionRule": ({ requestId }) => ({
      requestId,
      applied: false,
    }),
  })
  expect(await gateway.read()).toEqual({ ok: true, rules: [] })
  expect(await gateway.revoke("rule", "r1")).toEqual({ ok: true, applied: false })
  expect(asked.map(({ params }) => params)).toEqual([
    { requestId: "r0" },
    { requestId: "r1", ruleId: "rule" },
  ])
})

it("reads the trusted servers and names the one it stops trusting", async () => {
  const { gateway, asked } = over({
    "apps.trusted": () => ({ servers: ["board"] }),
    "apps.untrust": ({ requestId }) => ({ requestId, applied: true }),
  })
  expect(await gateway.trustedApps?.read()).toEqual({ ok: true, servers: ["board"] })
  expect(await gateway.trustedApps?.untrust("board", "r2")).toEqual({
    ok: true,
    applied: true,
  })
  expect(asked.at(-1)?.params).toEqual({ requestId: "r2", server: "board" })
})

it("says a refused or unanswered call did not happen as asked", async () => {
  const { gateway } = over({
    "conversation.permissionRules": refused,
    "conversation.revokePermissionRule": () => {
      throw losing()
    },
    "apps.trusted": refused,
    "apps.untrust": refused,
  })
  expect(await gateway.read()).toEqual({ ok: false })
  expect(await gateway.revoke("rule", "r1")).toEqual({ ok: false })
  expect(await gateway.trustedApps?.read()).toEqual({ ok: false })
  expect(await gateway.trustedApps?.untrust("board", "r2")).toEqual({ ok: false })
})
