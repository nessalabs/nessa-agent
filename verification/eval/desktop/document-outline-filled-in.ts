import assert from "node:assert/strict"
import { mkdtemp, rm, writeFile as writeHere } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { waitFor, type CheckContext, type WindowEngine } from "../src/index.ts"
import { sendText } from "../src/client-steps.ts"
import { chooseLayout } from "../issues/window/issues-view.ts"
import { artifactsNamed, openChat, readText } from "./artifacts.ts"
import { settled } from "./conversations.ts"
import { openCard, openLibraryPlace } from "./pages/library-tabs.ts"
import { editArtifact, end, publish, say, writeFile } from "./steps/artifacts.ts"

const outline = "# Lisbon\n\n## Where we stay\n\n## Getting around\n\n## What it costs\n"
const stay = "## Where we stay\n\nA flat in Alfama."
const around = "## Getting around\n\nLine 28."

export async function outlineFilledIn(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
): Promise<void> {
  const owner = await people.owner.app()
  const chat = await openChat(owner)
  const id = "${made.artifactId}"
  const signals = await mkdtemp(join(tmpdir(), "outline-"))
  const held = (name: string) => ({
    do: "run",
    script: `until [ -e '${join(signals, name)}' ]; do sleep 0.1; done`,
  })
  const goOn = (name: string) => writeHere(join(signals, name), "")
  try {
    await world.agent("codex").queueTurn({
      steps: [
        writeFile("outputs/lisbon.md", outline),
        publish("outputs/lisbon.md", undefined, { save: "made" }),
        held("first"),
        editArtifact(id, [{ old: "## Where we stay", new: stay }]),
        held("second"),
        editArtifact(id, [{ old: "## Getting around", new: around }]),
        held("last"),
        say("The costs are still open."),
        end,
      ],
    })
    const prompt = "plan our trip to Lisbon"
    await sendText(owner, chat, prompt)
    await waitFor(
      () => artifactsNamed(owner, chat, "lisbon.md"),
      (found) => found.length === 1,
      abort,
      "the outline to be published while the agent works",
    )

    const window = await people.owner.window(engine, { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await page.getByRole("tab", { name: "Artifacts" }).click()
    await openCard(page, "lisbon.md")
    const waits = (expected: readonly string[], what: string) =>
      waitFor(
        () =>
          page.locator("[data-unwritten]").evaluateAll((headings) =>
            headings.map((heading) => {
              const { unwritten, writer } = (heading as HTMLElement).dataset
              return [heading.textContent, unwritten, writer].filter(Boolean).join(" | ")
            }),
          ),
        (seen) => JSON.stringify(seen) === JSON.stringify(expected),
        abort,
        what,
      )
    const reads = async (headings: readonly string[], texts: readonly string[]) => {
      for (const name of headings) await page.getByRole("heading", { name }).waitFor()
      for (const text of texts) await page.getByText(text, { exact: true }).waitFor()
    }
    await waits(
      ["Where we stay | next | Codex", "Getting around | later", "What it costs | later"],
      "every section to wait, the first under the agent's name",
    )
    await goOn("first")
    await waits(
      ["Getting around | next | Codex", "What it costs | later"],
      "the name to move on once the first section is written",
    )
    await reads(["Where we stay", "Getting around"], ["A flat in Alfama."])
    await goOn("second")
    await waits(["What it costs | next | Codex"], "the last section to be next")
    await reads(["Getting around", "What it costs"], ["A flat in Alfama.", "Line 28."])
    await goOn("last")
    assert.equal(await settled(owner, chat, prompt, abort), "completed")
    await waits([], "a section that was never written to show as a plain heading")
    await reads(
      ["Where we stay", "Getting around", "What it costs"],
      ["A flat in Alfama.", "Line 28."],
    )
    assert.equal(
      await readText(owner, chat, "lisbon.md"),
      outline.replace("## Where we stay", stay).replace("## Getting around", around),
    )
    assert.deepEqual(window.errors(), [])
  } finally {
    for (const name of ["first", "second", "last"]) await goOn(name)
    await rm(signals, { recursive: true })
  }
}
