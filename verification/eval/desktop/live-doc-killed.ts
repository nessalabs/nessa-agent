import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext, type WindowEngine } from "../src/index.ts"
import {
  artifactsNamed,
  deleteArtifact,
  openArtifactInWindow,
  openChat,
  readText,
  runTurn,
} from "./artifacts.ts"
import { publish, writeFile } from "./steps/artifacts.ts"

const STEADY_READS = 20
const PLAN = "# Plan\n\nFirst day.\n"
const SAVED = "# Plan\n\nFirst day. We land at nine. Bring a coat.\n"

export async function onDisk(
  page: Page,
  table: "unsent" | "pieces" = "unsent",
): Promise<string[]> {
  return page.evaluate(
    (table) =>
      new Promise<string[]>((resolve, reject) => {
        const opening = indexedDB.open("nessa.sync")
        opening.onerror = () => reject(opening.error)
        opening.onsuccess = () => {
          const asked = opening.result.transaction(table).objectStore(table).getAll()
          asked.onerror = () => reject(asked.error)
          asked.onsuccess = () => {
            opening.result.close()
            resolve(
              asked.result.map((row: { sealed: Uint8Array }) =>
                new TextDecoder("latin1").decode(row.sealed),
              ),
            )
          }
        }
      }),
    table,
  )
}

async function typedAwayThenClosed(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
) {
  const owner = await people.owner.app()
  const chat = await openChat(owner)
  await runTurn(
    owner,
    world.agent("codex"),
    chat,
    "publish the plan",
    [writeFile("outputs/plan.md", PLAN), publish("outputs/plan.md")],
    "published",
    abort,
  )
  const text = (page: Page) => page.locator(".nessa-document-content")
  const openPlan = async (page: Page) => {
    await openArtifactInWindow(page, chat, "plan.md", abort)
    await waitFor(
      () => page.locator("[data-artifact-live]").getAttribute("data-artifact-live"),
      (at) => at === "shared",
      abort,
      "the document to be shared",
    )
  }

  const { page } = await people.owner.window(engine)
  await openPlan(page)
  await page.locator('[data-artifact-action="edit"]').click()
  await waitFor(
    () => text(page).getAttribute("contenteditable"),
    (editable) => editable === "true",
    abort,
    "the text to take typing",
  )
  await text(page).locator("p", { hasText: "First day." }).click()
  await page.keyboard.press("End")
  await page.keyboard.type(" We land at nine.")
  await waitFor(
    () => onDisk(page),
    (rows) => rows.length === 0,
    abort,
    "what was typed while connected to be saved and cleared",
  )

  await world.faults.kill("gateway", "SIGKILL")
  await page.keyboard.type(" Bring a coat.")
  const seen: number[] = []
  const kept = await waitFor(
    async () => {
      const rows = await onDisk(page)
      seen.unshift(rows.length)
      return rows
    },
    ({ length }) =>
      length > 0 &&
      seen.length >= STEADY_READS &&
      seen.slice(0, STEADY_READS).every((count) => count === length),
    abort,
    "what was typed while away to be on disk",
  )
  assert.equal(kept.join().includes("coat"), false, "nothing readable on disk")
  const context = page.context()
  const address = page.url()
  await page.close()

  await world.faults.restart("gateway")
  const restarted = await people.owner.app()
  const startAgain = async () => {
    const again = await context.newPage()
    await again.goto(address, { waitUntil: "domcontentloaded", timeout: 60_000 })
    return again
  }
  return { owner: restarted, chat, startAgain, openPlan, text }
}

export async function liveDocKilled(
  engine: WindowEngine,
  context: CheckContext,
): Promise<void> {
  const { abort } = context
  const { owner, chat, startAgain, openPlan, text } = await typedAwayThenClosed(
    engine,
    context,
  )
  const again = await startAgain()
  await waitFor(
    () => readText(owner, chat, "plan.md"),
    (saved) => saved === SAVED,
    abort,
    "what was typed while away to be saved without opening the document",
  )
  await waitFor(
    () => onDisk(again),
    (rows) => rows.length === 0,
    abort,
    "the saved typing to be cleared from the disk",
  )
  await openPlan(again)
  await waitFor(
    () => text(again).textContent(),
    (shown) => shown?.includes("First day. We land at nine. Bring a coat.") ?? false,
    abort,
    "the document to show what was typed while away, once",
  )
}

export async function liveDocDeletedMeanwhile(
  engine: WindowEngine,
  context: CheckContext,
): Promise<void> {
  const { abort } = context
  const { owner, chat, startAgain } = await typedAwayThenClosed(engine, context)
  const [plan] = await artifactsNamed(owner, chat, "plan.md")
  assert.ok(plan)
  await deleteArtifact(owner, plan.artifactId)

  const notice = (page: Page) => page.locator("[data-toast]")
  const shows = (page: Page) =>
    waitFor(
      () => notice(page).textContent(),
      (shown) => shown?.includes("You typed: Bring a coat.") ?? false,
      abort,
      "the notice to show the words that could not be saved",
    )
  const again = await startAgain()
  await shows(again)
  await again.close()

  const third = await startAgain()
  await shows(third)
  await notice(third).getByRole("button", { name: "Close" }).click()
  await waitFor(
    () => onDisk(third),
    (rows) => rows.length === 0,
    abort,
    "the words to be cleared once the notice was closed",
  )
}
