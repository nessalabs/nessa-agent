import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { crc32, deflateSync } from "node:zlib"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld, LEAD_AGENT } from "../world.ts"
import { WITH_WINDOW, chooseLayout, ownerWindow } from "../window/issues-view.ts"
import { ISSUES_PROJECT_ROW, PROJECT_CARD, PROJECTS_PLACE } from "../window/projects.ts"

const ORANGE = { from: 38, to: 48 }

function chunk(kind: string, data: Buffer): Buffer {
  const head = Buffer.alloc(8)
  head.writeUInt32BE(data.length, 0)
  head.write(kind, 4, "ascii")
  const sum = Buffer.alloc(4)
  sum.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])) >>> 0, 0)
  return Buffer.concat([head, data, sum])
}

function squarePng(size: number): Buffer {
  const header = Buffer.alloc(13)
  header.writeUInt32BE(size, 0)
  header.writeUInt32BE(size, 4)
  header.set([8, 2, 0, 0, 0], 8)
  const row = Buffer.alloc(1 + size * 3)
  for (let x = 0; x < size; x += 1) row.set([220, 90, 40], 1 + x * 3)
  const pixels = Buffer.concat(Array.from({ length: size }, () => row))
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(pixels)),
    chunk("IEND", Buffer.alloc(0)),
  ])
}

export default story(
  {
    rule: "PROJ-018",
    scenario: "icon-from-the-project-folder",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const folder = mkdtempSync(join(tmpdir(), "nessa-icon-"))
    mkdirSync(join(folder, "public"))
    writeFileSync(join(folder, "public", "favicon.png"), squarePng(64))
    writeFileSync(join(folder, "README.md"), "# Iconic\n")
    const name = `Iconic ${randomUUID().slice(0, 6)}`
    await asApp(people, async (client) => {
      const lead = (await client.calls.agents.list()).agents.find(
        (each) => each.agent === LEAD_AGENT,
      )
      assert.ok(lead, `the gateway has no ${LEAD_AGENT} agent configured`)
      const made = (
        await client.calls.projects.create(
          {
            name,
            agent: LEAD_AGENT,
            model: lead.defaultModel,
            coordinator: false,
            folder,
          },
          { requestId: randomUUID() },
        )
      ).channel
      const icon = (await client.calls.projects.getIcon({ channelId: made.channelId }))
        .icon
      assert.equal(icon?.mediaType, "image/png", "the gateway finds the folder's favicon")
    })

    const window = await ownerWindow(people)
    const page = window.page
    await chooseLayout(page, "Issues")
    await page.locator(PROJECTS_PLACE).click({ timeout: 15_000 })
    const card = page.locator(PROJECT_CARD, {
      has: page.getByText(name, { exact: true }),
    })
    await card.waitFor({ timeout: 15_000 })
    await waitFor(
      () =>
        card
          .locator(".glass-folder:not([data-neutral])")
          .evaluate((folder) =>
            Number(getComputedStyle(folder).getPropertyValue("--folder-hue")),
          ),
      (hue) => hue >= ORANGE.from && hue <= ORANGE.to,
      abort,
      "the orange icon to tint the project's folder",
    )
    const drawn = await waitFor(
      () =>
        page
          .locator(ISSUES_PROJECT_ROW, { has: page.getByText(name, { exact: true }) })
          .locator(".app-face img")
          .first()
          .getAttribute("src", { timeout: 1_000 })
          .catch(() => null),
      (src) => src?.startsWith("data:image/png") ?? false,
      abort,
      "the project's row in the sidebar to draw the icon the gateway found",
    )
    assert.ok(drawn)
    assert.deepEqual(window.errors(), [])
  },
)
