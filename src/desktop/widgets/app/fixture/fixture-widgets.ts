import { appWidget } from "../model/app-ref"

export const fixtureServer = "nessa-fixture"

export const fixtureResourceUri = "ui://nessa-fixture/app.html"

export const fixtureCallIdentity = {
  executionId: "fixture-execution",
  toolId: "fixture-call",
} as const

export function fixtureWidget(sessionId: string) {
  return appWidget(
    fixtureServer,
    sessionId,
    fixtureCallIdentity.executionId,
    fixtureCallIdentity.toolId,
  )
}
