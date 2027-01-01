import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { runTurn } from "./artifacts.ts"
import { createChatInWindow } from "./pages/workspace.ts"
import { showInvestigation, writeFile } from "./steps/artifacts.ts"

export const INVESTIGATION = "Three checks fail.investigation.json"
const LOG = "logs/run.log"
const LOG_TEXT = [
  "06:36:11 reading 2 projects",
  "06:36:11 warn: projects[0]: missing field ownBranches",
  "06:36:42 error: timed out waiting for a project",
  "06:36:43 1 failed, 0 passed",
  "",
].join("\n")
export const LABELS = Array.from(
  { length: 12 },
  (_, run) =>
    `Run ${run + 1}: ${run < 7 ? "passed" : "failed, the list of projects stayed empty and the check waited 30 seconds for it"}`,
)

export const claim = (
  id: string,
  say: string,
  text: string,
  becauseOf: readonly string[] = [],
) => ({
  id,
  say,
  becauseOf,
  evidence: [{ kind: "quote", text, path: LOG }],
})

export async function openInvestigation(
  { world, people, abort }: CheckContext,
  more: Record<string, unknown> = {},
) {
  const client = await people.owner.app()
  const agent = world.agent("codex")
  const window = await people.owner.window("chromium")
  const { page } = window
  await page.setViewportSize({ width: 1280, height: 860 })
  const chat = await createChatInWindow(
    page,
    client,
    agent,
    "open chat for the investigation",
    "investigation chat ready",
    abort,
  )
  const asks = (prompt: string, steps: readonly unknown[], answer: string) =>
    runTurn(client, agent, chat, prompt, steps, answer, abort)

  await asks(
    "find out why three checks fail",
    [
      writeFile(LOG, LOG_TEXT),
      showInvestigation(
        {
          name: "Three checks fail",
          question: "Why do three checks fail?",
          now: "the log of the last run",
          history: {
            title: "On main, newest on the right",
            rows: [
              {
                name: "Place a project",
                cells: LABELS.map((label, run) => ({
                  went: run < 7 ? "ok" : "bad",
                  label,
                })),
              },
            ],
          },
        },
        { save: "made" },
      ),
      showInvestigation({
        artifactId: "${made.artifactId}",
        ...more,
        claims: [
          claim("empty", "The list stays empty.", "timed out waiting for a project"),
        ],
      }),
    ],
    "looking",
  )

  const card = page.locator(`[data-artifact-chip="${INVESTIGATION}"]`).first()
  await waitFor(
    () => card.getAttribute("data-artifact-kind").catch(() => null),
    (kind) => kind === "investigation",
    abort,
    "the investigation to show as its own kind of card",
  )
  await card.click()
  const shown = page.locator("[data-investigation]")
  await shown.waitFor()
  return { client, window, page, chat, shown, asks }
}
