import assert from "node:assert/strict"
import { rmSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { projectChatInWindow } from "../linked-pages.ts"
import { runTurn } from "../artifacts.ts"
import { standInPhone } from "../simulators.ts"

type Frame = {
  readonly method?: string
  readonly params?: { readonly prompt?: readonly { readonly text?: string }[] }
}

export default story(
  {
    rule: "SIMVIEW-011",
    scenario: "agent-uses-the-phone",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const phone = standInPhone()
    let picture: string | undefined
    try {
      await world.server.restart({ env: phone.env })
      const owner = await people.owner.app()
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1280, height: 860 })
      const codex = world.agent("codex")
      await projectChatInWindow(page, owner, codex, "In the app.", abort)
      const chats = (await owner.sessions.list()).items
      const chat = chats[0]?.sessionId
      assert.ok(chat)

      const turn = async (text: string, script: string) => {
        const from = (await codex.frames()).length
        const steps = [
          { do: "run", title: "Shell", script, save: "ran" },
          { do: "text", chunks: ["${ran.stdout}"] },
        ]
        const said = await runTurn(owner, codex, chat, text, steps, "Done.", abort)
        const frames = (await codex.frames())
          .slice(from)
          .map(({ frame }) => frame as Frame)
        const prompts = frames.flatMap(({ method, params }) =>
          method === "session/prompt" ? (params?.prompt ?? []) : [],
        )
        return { said, told: prompts.map(({ text }) => text ?? "").join("\n") }
      }

      const pane = page.locator(".project-tab-body > .project-chat")
      await pane.getByRole("button", { name: "Pane actions" }).first().click()
      await page.getByRole("menuitem", { name: "Open simulator" }).click()
      const big = page.locator('[data-companion-view="simulator"]')
      await big.getByRole("button", { name: "Start iPhone 17" }).click()
      const access = big.locator("[data-agent-may]")
      await access.waitFor()
      assert.equal(await access.getAttribute("aria-label"), "Agent can use it")

      const first = await turn("What is beside us?", "true")
      assert.match(first.told, /nessa\/look, nessa\/items, nessa\/tap,/)
      const nessa = /`([^`]+) tool`/.exec(first.told)?.[1]
      assert.ok(nessa, "the agent is told the command")
      const tap = `${nessa} tool tap '{"x":5000,"y":2500}'`

      const used = await turn(
        "Look at it, then tap",
        [
          `seen=$(${nessa} tool nessa/look)`,
          `echo "$seen"`,
          `path=$(echo "$seen" | sed 's/.*"path":"\\([^"]*\\)".*/\\1/')`,
          `od -An -tx1 -N3 "$path"`,
          `${tap} && echo tapped`,
        ].join("\n"),
      )
      picture = /"path":"([^"]+)"/.exec(used.said)?.[1]
      assert.ok(picture, used.said)
      assert.match(used.said, /ff d8 ff\n/, "the file is a JPEG")
      assert.match(used.said, /\ntapped\n/)
      const touches = await waitFor(
        async () => phone.did().filter(({ input }) => input === 3),
        (did) => did.length === 2,
        abort,
        "the phone to be tapped",
      )
      assert.deepEqual(
        touches.map(({ type, x, y }) => [type, x, y]),
        [
          ["begin", 0.5, 0.25],
          ["end", 0.5, 0.25],
        ],
      )

      const arrow = big.locator("[data-agent-arrow]")
      await waitFor(
        async () => (await arrow.count()) && (await arrow.getAttribute("style")),
        (style) => String(style).includes("translate(50%, 25%)"),
        abort,
        "the agent's arrow to show where it tapped",
      )
      await turn(
        "Now tap General",
        [
          `items=$(${nessa} tool nessa/items)`,
          `id=$(echo "$items" | grep -o '[0-9a-f]\\{8\\}-e2')`,
          `${nessa} tool nessa/tap-item "{\\"elementId\\":\\"$id\\"}"`,
        ].join("\n"),
      )
      const second = await waitFor(
        async () => phone.did().filter(({ input }) => input === 3),
        (did) => did.length === 4,
        abort,
        "General to be tapped",
      )
      assert.deepEqual(second.at(-1), { input: 3, type: "end", x: 0.5, y: 0.275 })
      await waitFor(
        async () => (await arrow.count()) && (await arrow.getAttribute("style")),
        (style) => String(style).includes("translate(50%, 27.5%)"),
        abort,
        "the agent's arrow to show where the item was",
      )

      const glassMoves = () =>
        arrow
          .locator("svg")
          .evaluate((glass) => getComputedStyle(glass).animationName !== "none")
      await big.locator('[data-agent-arrow="resting"]').waitFor()
      assert.equal(await glassMoves(), true)
      await page.emulateMedia({ reducedMotion: "reduce" })
      assert.equal(await glassMoves(), false)
      await page.emulateMedia({ reducedMotion: "no-preference" })

      await access.click()
      await page.getByRole("menuitemradio", { name: /^Can look/ }).click()
      await big.getByRole("button", { name: "Agent can look" }).waitFor()
      await waitFor(
        async () => (await owner.sessions.get({ sessionId: chat })).companions ?? [],
        ([beside]) => beside?.lends === "reading",
        abort,
        "the choice to be saved",
      )
      const looks = await turn(
        "And now?",
        [
          `${nessa} tool nessa/look > /dev/null && echo looked`,
          `${tap} 2>&1 || echo refused`,
        ].join("\n"),
      )
      assert.match(looks.told, /nessa\/look, nessa\/items\./)
      assert.match(looks.said, /^looked\n/)
      assert.match(
        looks.said,
        /\nnot_lent: [^\n]*, it has nessa\/look, nessa\/items\nrefused\n/,
      )
      assert.equal(phone.did().filter(({ input }) => input === 3).length, 4)
    } finally {
      if (picture) rmSync(picture, { force: true })
      phone.remove()
    }
  },
)
