import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { openHostPage } from "../src/host-window.ts"
import { waitFor, type CheckContext, type WindowEngine } from "../src/index.ts"
import {
  artifactsNamed,
  deleteArtifact,
  openArtifactInWindow,
  openChat,
  readText,
  runTurn,
} from "./artifacts.ts"
import { onDisk } from "./live-doc-killed.ts"
import { publish, writeFile } from "./steps/artifacts.ts"

const PLAN = "# Plan\n\nFirst day.\n"

type KeyRequest = {
  readonly operation: "read" | "keep" | "forget"
  readonly gateway: string
  readonly key?: string
}

function keychain() {
  const keys = new Map<string, string>()
  return {
    keys,
    answer: ({ operation, gateway, key }: KeyRequest) => {
      if (operation === "read") return keys.get(gateway) ?? null
      if (operation === "forget") return keys.delete(gateway) ? null : null
      keys.set(gateway, key ?? "")
      return true
    },
  }
}

const text = (page: Page) => page.locator(".nessa-document-content")

export async function liveDocOffline(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
): Promise<void> {
  const owner = await people.owner.app()
  const chat = await openChat(owner)
  await runTurn(
    owner,
    world.agent("codex"),
    chat,
    "publish the plan",
    [
      writeFile("outputs/plan.md", PLAN),
      publish("outputs/plan.md"),
      writeFile("outputs/other.md", "# Other\n\nSomething else.\n"),
      publish("outputs/other.md"),
    ],
    "published",
    abort,
  )

  const first = await people.owner.window(engine, { host: "desktop" })
  const context = first.page.context()
  await first.page.close()
  const { keys, answer } = keychain()
  await context.exposeFunction("__NESSA_PERSON_KEY", answer)
  const start = async () => {
    const page = await context.newPage()
    assert.ok(world.gateway)
    await openHostPage(page, {
      url: world.gateway.url,
      credential: readFileSync(world.gateway.appTokenFile, "utf8").trim(),
      engine,
    })
    return page
  }
  const open = async (page: Page, name: string) => {
    await openArtifactInWindow(page, chat, name, abort)
    await waitFor(
      () => page.locator("[data-artifact-live]").getAttribute("data-artifact-live"),
      (at) => at === "shared",
      abort,
      `${name} to be shown`,
    )
  }
  const edit = async (page: Page) => {
    await page.locator('[data-artifact-action="edit"]').click()
    await waitFor(
      () => text(page).getAttribute("contenteditable"),
      (editable) => editable === "true",
      abort,
      "the text to take typing",
    )
  }
  const typeAfter = async (page: Page, after: string, words: string) => {
    await text(page).locator("p", { hasText: after }).click()
    await page.keyboard.press("End")
    await page.keyboard.type(words)
  }
  const shows = (page: Page, words: string) =>
    waitFor(
      () => text(page).textContent(),
      (shown) => shown?.includes(words) ?? false,
      abort,
      `the document to show "${words}"`,
    )
  const pieces = (page: Page) => onDisk(page, "pieces")

  const before = await start()
  await open(before, "plan.md")
  await edit(before)
  await typeAfter(before, "First day.", " We land at nine.")
  await waitFor(
    async () => (await onDisk(before)).length === 0 && (await pieces(before)).length > 0,
    (kept) => kept,
    abort,
    "the saved text to be on this computer",
  )
  assert.equal(keys.size, 1, "the keychain holds one key")
  assert.equal(
    (await pieces(before)).join().includes("land"),
    false,
    "nothing readable on disk",
  )
  await waitFor(
    () => readText(owner, chat, "plan.md").catch(() => ""),
    (saved) => saved.length > 0,
    abort,
    "the document to be read",
  )
  await before.waitForTimeout(500)
  await before.close()

  const away = await start()
  await open(away, "other.md")
  await away.keyboard.press("Escape")
  await waitFor(
    () => text(away).count(),
    (count) => count === 0,
    abort,
    "the other document to close",
  )
  await world.faults.kill("gateway", "SIGKILL")
  await openArtifactInWindow(away, chat, "plan.md", abort)
  await shows(away, "First day. We land at nine.")
  assert.match((await away.locator("body").textContent()) ?? "", /Reconnecting…/)
  await edit(away)
  await typeAfter(away, "First day.", " Bring a coat.")
  await waitFor(
    () => onDisk(away),
    (rows) => rows.length > 0,
    abort,
    "what was typed while away to be on disk",
  )
  await away.waitForTimeout(500)
  await away.close()

  await world.faults.restart("gateway")
  const restarted = await people.owner.app()
  const back = await start()
  await waitFor(
    () => readText(restarted, chat, "plan.md"),
    (saved) => saved === "# Plan\n\nFirst day. We land at nine. Bring a coat.\n",
    abort,
    "what was typed while away to be saved once",
  )
  await open(back, "plan.md")
  await shows(back, "First day. We land at nine. Bring a coat.")
  await back.waitForTimeout(500)
  await back.close()

  const [plan] = await artifactsNamed(restarted, chat, "plan.md")
  assert.ok(plan)
  const kept = await start()
  const { length } = await pieces(kept)
  assert.ok(length > 0)
  await kept.close()
  await deleteArtifact(restarted, plan.artifactId)
  const after = await start()
  await waitFor(
    () => pieces(after),
    (rows) => rows.length < length,
    abort,
    "the deleted document to go from this computer without opening it",
  )
}
