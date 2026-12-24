import assert from "node:assert/strict"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { otelIds, startFakeOtlpCollector } from "../fake-otlp-collector.ts"
import { settleTurn } from "../group-turns.ts"

const EXPORT_TIMEOUT_MS = 20_000
const LIST_TIMEOUT_MS = 30_000

type TurnOriginRecord = {
  readonly kind?: string
  readonly target?: {
    readonly conversationId?: string
    readonly executionId?: string
  }
  readonly origin?: { readonly kind?: string }
  readonly sentFrom?: { readonly client?: string; readonly spoken?: boolean }
}

function readTurnOrigins(namespace: string): readonly TurnOriginRecord[] {
  const dir = join(namespace, "conversations", "audit", "turn-origins")
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .map((name) => JSON.parse(readFileSync(join(dir, name), "utf8")) as TurnOriginRecord)
}

function configureOtelTelemetry(namespace: string, endpoint: string): void {
  const configPath = join(namespace, "config.json")
  const existing = existsSync(configPath)
    ? (JSON.parse(readFileSync(configPath, "utf8")) as Record<string, unknown>)
    : {}
  const updated = {
    ...existing,
    telemetry: {
      otel: {
        enabled: true,
        endpoint,
      },
    },
  }
  writeFileSync(configPath, `${JSON.stringify(updated, null, 2)}\n`, { mode: 0o600 })
}

export default story(
  {
    rule: "TELEM-001",
    scenario: "typed-turn-origin-audit-and-otel-spans",
    needs: ["world.local", "people.window", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway, "world has a gateway")
    const collector = await startFakeOtlpCollector()
    try {
      configureOtelTelemetry(world.gateway.namespace, collector.endpoint)
      await world.server.restart()

      const owner = await people.owner.app()
      const window = await people.owner.window("chromium")
      const { page } = window
      try {
        const promptText = `telemetry secret phrase ${seed}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`telemetry reply ${seed}`] }, { do: "end" }],
        })
        const field = page
          .locator("[data-pane-key][data-pane-focused] textarea[aria-label='Message']")
          .first()
        await field.waitFor({ timeout: 15_000 })
        await field.fill(promptText)
        await page
          .locator("[data-pane-key][data-pane-focused]")
          .getByRole("button", { name: "Send" })
          .click({ timeout: 10_000 })

        const conversationId = await waitFor(
          async () => {
            const listed = await owner.calls.sessions.list()
            for (const each of listed.conversations) {
              const view = await owner.calls.sessions
                .get({ conversationId: each.conversationId })
                .catch(() => null)
              if (view?.messages.some((message) => message.userText === promptText)) {
                return each.conversationId
              }
            }
            return undefined
          },
          (id) => id !== undefined,
          AbortSignal.any([abort, AbortSignal.timeout(LIST_TIMEOUT_MS)]),
          "typed telemetry conversation to appear",
        )
        assert.ok(conversationId)

        assert.equal(
          await settleTurn(owner, conversationId, promptText, abort),
          "completed",
          "typed turn completes",
        )
        const view = await owner.calls.sessions.get({ conversationId })
        const turn = view.messages.find((each) => each.userText === promptText)
        assert.ok(turn?.executionId, "completed turn has an executionId")

        const origin = readTurnOrigins(world.gateway.namespace).find(
          (record) =>
            record.target?.conversationId === conversationId &&
            record.target?.executionId === turn.executionId,
        )
        assert.equal(origin?.kind, "conversation_turn_origin")
        assert.equal(origin?.origin?.kind, "person")
        assert.equal(origin?.sentFrom?.client, "nessa-browser")
        assert.equal(origin?.sentFrom?.spoken, false)

        await waitFor(
          async () =>
            collector.holds(
              conversationId,
              turn.executionId,
              "nessa.turn",
              "nessa.turn.admitted",
              "completed",
            ),
          (exported) => exported,
          AbortSignal.any([abort, AbortSignal.timeout(EXPORT_TIMEOUT_MS)]),
          `collector to receive nessa.turn span for ${turn.executionId}`,
        )

        const turnIds = otelIds(`${conversationId}/${turn.executionId}`, "turn")
        await waitFor(
          async () =>
            collector
              .spans()
              .some(
                (span) =>
                  span.name.startsWith("invoke_agent") &&
                  span.traceId === turnIds.traceId &&
                  span.parentSpanId === turnIds.spanId,
              ),
          (found) => found,
          AbortSignal.any([abort, AbortSignal.timeout(EXPORT_TIMEOUT_MS)]),
          `collector to receive invoke_agent child span under ${turnIds.spanId}`,
        )

        assert.ok(
          collector.holds("nessa.origin.kind", "person", "nessa-browser"),
          "exported turn records person origin through nessa-browser",
        )
        assert.equal(
          collector.anyHolds(promptText),
          false,
          "exported telemetry never contains the message words",
        )
      } finally {
        await window.close()
      }
    } finally {
      await collector.close()
    }
  },
)
