import assert from "node:assert/strict"
import { mkdirSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type { Page } from "playwright"
import { openSettings, waitFor, type CheckContext } from "../src/index.ts"

const SKILL = `---
name: review-changes
description: Reading a change before it is merged. ${"Use it for every change, large or small, and say what is wrong. ".repeat(8)}
---
# How to read

Read every changed line twice.
`
const AGENT = `---
name: Reviewer
description: Reads a change and looks for faults
skills: review-changes
---
Read the whole change first.
`

const WIDTHS = [1280, 640]

async function staysInside(page: Page, where: string, abort: AbortSignal) {
  const before = page.viewportSize()
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 })
    await waitFor(
      () =>
        page.evaluate(() => {
          const edge = document.documentElement.clientWidth
          const places = [
            ...document.querySelectorAll<HTMLElement>("[data-definitions] *"),
          ]
            .map((each) => each.getBoundingClientRect())
            .filter(({ width, height }) => width > 0 && height > 0)
          return places.length === 0
            ? undefined
            : Math.max(
                0,
                ...places.map(({ left, right }) =>
                  Math.round(Math.max(right - edge, -left)),
                ),
              )
        }),
      (past) => past === 0,
      abort,
      `${where} to end inside a ${width} px window`,
    )
  }
  if (before) await page.setViewportSize(before)
}

async function nothingBetween(page: Page, abort: AbortSignal) {
  const before = page.viewportSize()
  await page.setViewportSize({ width: 640, height: 900 })
  await waitFor(
    async () => {
      const text = await page.locator(".defs-sheet").boundingBox()
      const details = await page.locator(".defs-side").boundingBox()
      return text && details ? details.y - (text.y + text.height) : undefined
    },
    (gap) => gap !== undefined && gap >= 0 && gap <= 40,
    abort,
    "the details to follow right under a short text",
  )
  if (before) await page.setViewportSize(before)
}

async function headerStays(page: Page, abort: AbortSignal) {
  const before = page.viewportSize()
  await page.setViewportSize({ width: 1280, height: 300 })
  await page.locator(".settings-scroll").evaluate((list) => {
    list.scrollTop = list.scrollHeight
  })
  await waitFor(
    () =>
      page.evaluate(() => {
        const list = document.querySelector(".settings-scroll")
        const header = document.querySelector(".defs-pinned")
        const title = header?.querySelector("h1, h2")
        if (!list || !header || !title) return undefined
        const { left, top, width, height } = title.getBoundingClientRect()
        const inFront = document.elementFromPoint(left + width / 2, top + height / 2)
        return {
          hasMoved: list.scrollTop > 0,
          isAtTheTop:
            header.getBoundingClientRect().top === list.getBoundingClientRect().top,
          isCovered: header.hasAttribute("data-stuck"),
          isInFront: title.contains(inFront),
        }
      }),
    (now) => now !== undefined && Object.values(now).every(Boolean),
    abort,
    "the header to stay in front while the list scrolls",
  )
  if (before) await page.setViewportSize(before)
}

export async function agentsAndSkills(
  engine: "chromium" | "webkit",
  { world, people, abort }: CheckContext,
): Promise<void> {
  const served = world.gateway
  assert.ok(served !== undefined)
  const put = (path: string, text: string) => {
    const file = join(served.directory, "home", path)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, text)
  }
  put(".agents/skills/review-changes/SKILL.md", SKILL)
  put(
    ".agents/.skill-lock.json",
    JSON.stringify({
      version: 3,
      skills: {
        "review-changes": { source: "cloudflare/skills", sourceType: "github" },
      },
    }),
  )
  put(".claude/agents/reviewer.md", AGENT)
  put(".claude/agents/broken.md", "---\nname: Broken\n---\nNo description.\n")

  const owner = await people.owner.app()
  const opened = await people.owner.window(engine)
  const { page } = opened
  const press = (name: string | RegExp) =>
    page
      .getByRole("button", { name, exact: typeof name === "string" })
      .last()
      .click()
  const kept = async () => {
    const kinds = ["agent", "skill"] as const
    const lists = await Promise.all(
      kinds.map(async (kind) =>
        (await owner.definitions.list({ kind })).items.map((item) => ({ kind, ...item })),
      ),
    )
    return lists
      .flat()
      .map(({ kind, name, latest, inUse, look, runs }) => ({
        ref: `${kind}/${name}`,
        latest,
        inUse,
        hasLook: look !== undefined,
        skills: runs?.skills.map((skill) => skill.name) ?? [],
      }))
      .sort((a, b) => a.ref.localeCompare(b.ref))
  }

  await openSettings(page, abort, "Agents and skills")
  await press("1 skill on this computer")
  await page.getByRole("heading", { name: "Skills on this computer" }).waitFor()
  await page.getByRole("button", { name: "Add Review changes" }).waitFor()
  await page.getByRole("heading", { name: "Cloudflare" }).waitFor()
  await staysInside(page, "The skills found", abort)
  await headerStays(page, abort)
  const lines = await page
    .locator("[data-found] small > span")
    .evaluate((text) => text.clientHeight / parseFloat(getComputedStyle(text).lineHeight))
  assert.equal(Math.round(lines * 10) / 10, 2, "a long description takes two lines")
  await press("Agents and skills")
  await press("1 agent on this computer")
  await page.getByRole("heading", { name: "Agents on this computer" }).waitFor()
  assert.match(
    (await page.locator("[data-unusable]").textContent()) ?? "",
    /^Broken.*description/i,
  )
  await staysInside(page, "The agents found", abort)
  await press("Add Reviewer")
  await page.locator('[data-definition="agent/reviewer"]').waitFor()
  assert.deepEqual(await kept(), [
    {
      ref: "agent/reviewer",
      latest: 1,
      inUse: 1,
      hasLook: false,
      skills: ["review-changes"],
    },
    { ref: "skill/review-changes", latest: 1, inUse: 1, hasLook: false, skills: [] },
  ])
  await staysInside(page, "The list", abort)

  await page.locator('[data-definition="skill/review-changes"]').click()
  await press("Edit")
  await page
    .getByRole("textbox", { name: "Text", exact: true })
    .fill("# How to read\n\nRead it once.\n")
  await staysInside(page, "The editor", abort)
  await press("Save")
  await page.getByLabel("What changed").fill("Once is enough")
  await press("Save and use")
  await waitFor(
    async () => (await kept())[1],
    (skill) => skill.latest === 2 && skill.inUse === 2,
    abort,
    "the changed skill to be in use",
  )
  const { text } = await owner.definitions.readFile({
    kind: "skill",
    name: "review-changes",
    version: 2,
    path: "SKILL.md",
  })
  assert.equal(
    text,
    SKILL.replace("Read every changed line twice.", "Read it once."),
    "the header and every other line stay as they were",
  )
  await nothingBetween(page, abort)
  await staysInside(page, "One skill", abort)
  await press("Agents and skills")

  await press("New agent")
  await page.getByLabel("Name", { exact: true }).fill("Bug hunter")
  await press("Create")
  await page.getByLabel("When to use it").fill("Finds the cause of a fault")
  await page
    .getByRole("textbox", { name: "Text", exact: true })
    .fill("Find the cause first.\n")
  await press("Save")
  await page.getByRole("tab", { name: "Skills" }).click()
  await page.getByRole("button", { name: "Add Review changes" }).click()
  await waitFor(
    kept,
    (all) => all[0].ref === "agent/bug-hunter" && all[0].inUse === 2,
    abort,
    "the new agent to have the skill",
  )
  assert.deepEqual((await kept())[0], {
    ref: "agent/bug-hunter",
    latest: 2,
    inUse: 2,
    hasLook: true,
    skills: ["review-changes"],
  })
  await staysInside(page, "One agent", abort)
  assert.deepEqual(opened.errors(), [])
}
