import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  artifactsNamed,
  openChat,
  readText,
  runTurn,
  openArtifactInWindow,
} from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const RESEARCH = [
  "# Research",
  "",
  "Notes.",
  "",
  "The agent wrapped",
  "this short line.",
  "",
  "- A list item",
  "  wrapped too.",
  "",
  "A hard break  ",
  "stays a line break.",
  "",
  "```",
  "code keeps",
  "its lines",
  "```",
  "",
].join("\n")

async function measure(artifact: Locator) {
  return artifact.evaluate((root) => {
    const blocks = Array.from(
      root.querySelectorAll<HTMLElement>(
        ".nessa-document-content [data-slate-node=element]",
      ),
    )
    const block = (start: string) => {
      const element = blocks.find((node) => node.textContent?.startsWith(start))!
      const tops = new Set<number>()
      const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const range = document.createRange()
        range.selectNodeContents(node)
        for (const rect of Array.from(range.getClientRects()))
          if (rect.width > 0) tops.add(Math.round(rect.top))
      }
      return { text: element.textContent ?? "", lines: tops.size }
    }
    const code = root.querySelector<HTMLElement>(".nessa-document-code")
    return {
      paragraph: block("The agent wrapped"),
      item: block("A list item"),
      hard: block("A hard break"),
      code: Array.from(
        code?.querySelectorAll("[data-slate-node=element]") ?? [],
        (line) => line.textContent,
      ),
    }
  })
}

export default story(
  {
    rule: "ARTIFACT-022",
    scenario: "soft-breaks-flow-to-the-page-width",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "agent.mock",
      "artifact.window",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the research",
      [writeFile("outputs/research.md", RESEARCH), publish("outputs/research.md")],
      "published",
      abort,
    )
    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const page = window.page
      await page.setViewportSize({ width: 1600, height: 900 })
      await openArtifactInWindow(page, chat, "research.md", abort)
      const artifact = page.locator("[data-artifact-view]")
      await waitFor(
        () => artifact.locator(".nessa-document-code").count(),
        (n) => n > 0,
        abort,
        "the document",
      )
      const shown = await measure(artifact)
      assert.equal(shown.paragraph.text, "The agent wrapped this short line.")
      assert.equal(
        shown.paragraph.lines,
        1,
        `the paragraph flows to the page width: ${JSON.stringify(shown)}`,
      )
      assert.equal(shown.item.text, "A list item wrapped too.")
      assert.equal(
        shown.item.lines,
        1,
        `the list item flows to the page width: ${JSON.stringify(shown)}`,
      )
      assert.equal(shown.hard.lines, 2, `the hard break stays: ${JSON.stringify(shown)}`)
      assert.deepEqual(shown.code, ["code keeps", "its lines"])

      await artifact.locator('[data-artifact-action="edit"]').click()
      await artifact.locator('[data-slate-editor][contenteditable="true"]').waitFor()
      await artifact.locator('[data-artifact-action="edit"]').click()
      await waitFor(
        () => artifact.locator('[data-slate-editor][contenteditable="true"]').count(),
        (n) => n === 0,
        abort,
        "Done to leave editing",
      )
      assert.equal(await readText(owner, chat, "research.md"), RESEARCH)
      assert.equal((await artifactsNamed(owner, chat, "research.md"))[0]?.version, 1)
      assert.deepEqual(window.errors(), [], `${engine}: the window logged no errors`)
    }
  },
)
