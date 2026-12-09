import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { waitFor } from "../../src/index.ts"

export const TABLE_LINES: readonly string[] = [
  "| Option | Price | Includes | Availability |",
  "| --- | --- | --- | --- |",
  "| Single ticket | $16.99 CAD | One screening, general admission (unassigned seating) | On sale since Sept 29; per-screening status unconfirmed |",
  "| Cine-Maniac Pass | $150 CAD | All Scotiabank screenings, `rush` priority, social events | |",
  "",
  "| Film | Venue | Date | Time | Runtime | Format | Language | Seats left |",
  "| --- | --- | --- | --- | ---: | --- | --- | ---: |",
  "| The Last Projectionist | Cineplex Scotiabank Theatre | Sat Oct 17 | 12:30 pm | 104 min | DCP | English | 42 |",
  "| Night Shift at the Lighthouse | CineCycle | Sat Oct 17 | 11:59 pm | 88 min | 16 mm | French, English subtitles | 9 |",
]

export const CODE_LINES: readonly string[] = [
  "```ts",
  "const seatsLeft = 42",
  "```",
  "",
  "```text",
  "/home/node/.claude/projects/-home-node--nessa-workspaces-ab660baf/ebaaed71-0b9e-4c3e-9d25-2c8f3a3b1e77.jsonl  185 lines  292 KB  07:42:29Z to 23:16:48Z",
  "```",
  "",
  "```mermaid",
  "flowchart LR",
  "  A[Seats] --> B[Sold]",
  "```",
]

export const MATH_LINES: readonly string[] = [
  "Euler: $e^{i\\pi} + 1 = 0$, and $x^2$ stays in the line.",
  "",
  "$$",
  "\\int_0^1 x \\, dx = \\frac{1}{2}",
  "$$",
]

export const FENCED_CODE: readonly string[] = [
  "const seatsLeft = 42",
  "/home/node/.claude/projects/-home-node--nessa-workspaces-ab660baf/ebaaed71-0b9e-4c3e-9d25-2c8f3a3b1e77.jsonl  185 lines  292 KB  07:42:29Z to 23:16:48Z",
]

export async function assertCodeBlocksShowCode(
  message: Locator,
  abort: AbortSignal,
): Promise<void> {
  const read = async () => {
    if ((await message.count()) === 0) return []
    return message.evaluate((element) =>
      Array.from(element.querySelectorAll('[data-slot="code-block"]')).map((block) => ({
        text: Array.from(block.querySelectorAll("*"))
          .map((each) => each.shadowRoot?.textContent ?? "")
          .join(""),
        height: block.getBoundingClientRect().height,
      })),
    )
  }
  const blocks = await waitFor(
    read,
    (list) =>
      list.length === FENCED_CODE.length &&
      list.every(
        (block, index) =>
          block.height > 0 &&
          FENCED_CODE[index].split("\n").every((line) => block.text.includes(line)),
      ),
    abort,
    "code blocks in reply to render their lines",
  )
  assert.equal(blocks.length, FENCED_CODE.length)
}
