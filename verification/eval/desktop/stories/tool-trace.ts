import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const TRACE_PAUSE_MS = 400
const TRACE_CALLS = [
  {
    tool: "list_files",
    title: undefined as string | undefined,
    status: "completed" as const,
    arguments: { path: "src/desktop" },
  },
  {
    tool: "inspect_broken_schema",
    title:
      "Inspecting a deliberately long tool title that overflows the name column before the time axis",
    status: "failed" as const,
    arguments: { target: "schema.json" },
  },
  {
    tool: "summarize_findings",
    title: undefined as string | undefined,
    status: "completed" as const,
    arguments: { section: "summary" },
  },
] as const

export default story(
  {
    rule: "TRACE-001",
    scenario: "tool-trace-waterfall-live-and-settled",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for tool trace check",
      "tool trace ready",
      abort,
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    const replyText = "trace waterfall completed"

    await agent.queueTurn({
      steps: [
        {
          do: "tool",
          title: TRACE_CALLS[0].tool,
          rawInput: TRACE_CALLS[0].arguments,
        },
        { do: "pause", ms: TRACE_PAUSE_MS },
        {
          do: "tool",
          title: TRACE_CALLS[1].title,
          status: "failed",
          rawInput: TRACE_CALLS[1].arguments,
        },
        { do: "pause", ms: TRACE_PAUSE_MS },
        {
          do: "tool",
          title: TRACE_CALLS[2].tool,
          rawInput: TRACE_CALLS[2].arguments,
        },
        { do: "pause", ms: 2_000 },
        { do: "text", chunks: [replyText] },
        { do: "end" },
      ],
    })

    await page.getByRole("textbox", { name: "Message" }).first().fill("run three tools")
    await page.getByRole("button", { name: "Send" }).first().click()

    const liveDrawn = await waitFor(
      () =>
        page.evaluate(
          (names) => {
            const works = document.querySelectorAll(
              '.workspace-work[data-status="running"]',
            )
            if (works.length !== 1) return null
            const work = works[0]
            const rows = work.querySelectorAll('[data-slot="tool-trace-step"]')
            if (rows.length !== names.length) return null
            const last = rows[rows.length - 1]?.textContent ?? ""
            const label = names.find((tool) => last.includes(tool)) ?? null
            const countIn = (text: string | null | undefined) =>
              label ? (text ?? "").split(label).length - 1 : 0
            const liveRows = Array.from(
              work
                .closest(".workspace-transcript")
                ?.querySelectorAll(".workspace-live") ?? [],
            )
            return {
              label,
              line:
                work.querySelector('[data-slot="tool-trace-line"]')?.textContent ?? "",
              liveCount: liveRows.length,
              times:
                countIn(work.closest(".workspace-message")?.textContent) +
                liveRows.reduce((sum, row) => sum + countIn(row.textContent), 0),
            }
          },
          TRACE_CALLS.map((call) => call.title ?? call.tool),
        ),
      (snapshot) => snapshot !== null,
      abort,
      "live running tool trace with 3 steps to render",
    )
    assert.ok(liveDrawn !== null)
    assert.equal(liveDrawn.liveCount, 0, "no duplicate live row under running trace")
    assert.equal(liveDrawn.times, 1, "active tool is named once")
    assert.ok(liveDrawn.line.includes("Working"), `live line reads ${liveDrawn.line}`)

    const settledView = await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "trace turn to complete",
    )
    const turn = settledView.messages.find(
      (message) => !seen.has(message.executionId) && message.status === "completed",
    )
    assert.ok(turn, "trace turn completed")
    const tools = settledView.tools.filter(
      (tool) => tool.executionId === turn.executionId,
    )
    assert.equal(tools.length, TRACE_CALLS.length)
    for (const [index, tool] of tools.entries()) {
      const call = TRACE_CALLS[index]
      assert.equal(tool.status, call.status)
      assert.equal(typeof tool.startedAtMs, "number")
      assert.equal(typeof tool.endedAtMs, "number")
      assert.ok((tool.endedAtMs as number) >= (tool.startedAtMs as number))
      const parsed = JSON.parse(tool.input ?? "null") as unknown
      const own =
        parsed && typeof parsed === "object" && "arguments" in parsed && "tool" in parsed
          ? JSON.stringify((parsed as { readonly arguments: unknown }).arguments)
          : JSON.stringify(parsed)
      assert.equal(
        own,
        JSON.stringify(call.arguments),
        `call ${index + 1} recorded its input`,
      )
    }
    for (let index = 1; index < tools.length; index += 1) {
      const gap =
        (tools[index].startedAtMs as number) - (tools[index - 1].endedAtMs as number)
      assert.ok(gap >= TRACE_PAUSE_MS - 100, `call ${index + 1} gap ${gap}ms`)
    }

    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: replyText })
    const line = message.locator('[data-slot="tool-trace-line"]')
    await waitFor(
      async () =>
        (await line.count()) === 1 &&
        (await line.getAttribute("aria-expanded")) === "false" &&
        ((await line.textContent()) ?? "").includes(`Ran ${TRACE_CALLS.length} tools`),
      (folded) => folded,
      abort,
      "settled trace to render folded line",
    )

    const placeOf = (locator: Locator) =>
      locator.evaluate((element) => {
        const scroller = element.closest(".workspace-transcript")
        return {
          top: element.getBoundingClientRect().top,
          scroll: scroller instanceof HTMLElement ? scroller.scrollTop : 0,
        }
      })
    const assertStayed = (
      before: { readonly top: number; readonly scroll: number },
      after: { readonly top: number; readonly scroll: number },
      what: string,
    ) => {
      const up = before.top - after.top
      const down = after.top - before.top
      const scrollDelta = after.scroll - before.scroll
      assert.ok(up <= 1, `${what} moved up ${up.toFixed(1)}px`)
      assert.ok(
        !(down > 1 && scrollDelta > -down + 1),
        `${what} moved down ${down.toFixed(1)}px while scroll moved ${scrollDelta.toFixed(1)}px`,
      )
    }
    const waitDisclosureSettled = (what: string) =>
      waitFor(
        () =>
          page.evaluate(() => {
            const scroller = document.querySelector(".workspace-transcript")
            const moving = Array.from(
              scroller?.querySelectorAll('[data-slot="tool-trace"]') ?? [],
            ).some((trace) =>
              (trace.getAnimations?.({ subtree: true }) ?? []).some(
                (animation) => animation.playState === "running",
              ),
            )
            return (
              scroller !== null &&
              !scroller.hasAttribute("data-disclosure-hold") &&
              !moving
            )
          }),
        (settled) => settled,
        abort,
        what,
      )

    await line.scrollIntoViewIfNeeded()
    const lineAt = await placeOf(line)
    await line.evaluate((element) => (element as HTMLElement).click())
    await waitDisclosureSettled("tool trace open disclosure to settle")
    assertStayed(lineAt, await placeOf(line), "opening tool trace")

    const rows = message.locator('[data-slot="tool-trace-step"]')
    await waitFor(
      async () =>
        (await line.count()) === 1 &&
        (await line.getAttribute("aria-expanded")) === "true" &&
        (await rows.count()) === TRACE_CALLS.length,
      (opened) => opened,
      abort,
      "tool trace to expand to 3 rows",
    )

    const drawn = await rows.evaluateAll((elements) =>
      elements.map((row) => {
        const bar = row.querySelector('[data-slot="tool-trace-bar"]')
        const track = bar?.parentElement?.getBoundingClientRect()
        const box = bar?.getBoundingClientRect()
        const column = row.children[1]
        const parts =
          column instanceof HTMLElement
            ? Array.from(column.children).filter(
                (part) => !part.classList.contains("sr-only"),
              )
            : []
        const label = parts[0]
        const detailEl =
          column instanceof HTMLElement ? column.querySelector("[data-cut]") : null
        return {
          status: (row as HTMLElement).dataset.status,
          at:
            bar && track && track.width && box
              ? (box.left - track.left) / track.width
              : null,
          width: box?.width ?? 0,
          height: box?.height ?? 0,
          over: bar && track && box ? box.right - track.right : 0,
          name:
            column instanceof HTMLElement && track
              ? {
                  text: label?.textContent ?? "",
                  past: Math.max(
                    ...[column, ...parts].map(
                      (part) => part.getBoundingClientRect().right - track.left,
                    ),
                  ),
                  cut: label ? label.scrollWidth > label.clientWidth : false,
                  color: label ? getComputedStyle(label).color : "",
                  detail: detailEl
                    ? {
                        text: detailEl.textContent ?? "",
                        from: (detailEl as HTMLElement).dataset.cut ?? null,
                      }
                    : null,
                }
              : null,
        }
      }),
    )

    const firstStart = tools[0].startedAtMs as number
    const span = Math.max(
      1,
      ...tools.map((tool) => (tool.endedAtMs as number) - firstStart),
    )
    for (const [index, row] of drawn.entries()) {
      const call = TRACE_CALLS[index]
      assert.equal(row.status, call.status)
      assert.ok(row.at !== null, `row ${index + 1} has a bar`)
      const expectedAt = ((tools[index].startedAtMs as number) - firstStart) / span
      assert.ok(Math.abs(row.at - expectedAt) <= 0.05)
      assert.ok(row.width + 0.5 >= row.height)
      assert.ok(row.over <= 0.5)
      assert.ok(row.name !== null && row.name.past <= 0.5)
      if (call.title) {
        assert.equal(row.name.cut, true, `row ${index + 1} long title is truncated`)
        assert.equal(row.name.text, call.title)
      } else {
        assert.equal(row.name.cut, false, `row ${index + 1} verb is not truncated`)
      }
      if (row.name.detail) {
        const isPath =
          !/\s/.test(row.name.detail.text) && row.name.detail.text.includes("/")
        assert.equal(row.name.detail.from, isPath ? "start" : "end")
      }
    }

    const fine = drawn.find((row) => row.status !== "failed" && row.name)
    for (const row of drawn) {
      if (row.status === "failed" && fine && row.name) {
        assert.equal(row.name.color, fine.name?.color)
      }
    }

    const askedIndex = TRACE_CALLS.findIndex(
      (call) => Object.keys(call.arguments).length > 0,
    )
    const callRow = rows.nth(askedIndex)
    const rowAt = await placeOf(callRow)
    await callRow.evaluate((element) => (element as HTMLElement).click())
    await waitDisclosureSettled("tool call card disclosure to settle")
    assertStayed(rowAt, await placeOf(callRow), "opening tool call card")

    const controlsId = await callRow.getAttribute("aria-controls")
    assert.ok(controlsId, "tool call row carries aria-controls")
    const card = message.locator(`[id="${controlsId}"]`)
    await card.getByRole("tab", { name: "Input" }).click()
    const expectedInputValue = String(Object.values(TRACE_CALLS[askedIndex].arguments)[0])
    const activePanel = card.locator('[role="tabpanel"][data-state="active"]')
    await waitFor(
      async () =>
        (await activePanel.count()) > 0
          ? ((await activePanel.textContent()) ?? "")
          : null,
      (text) => text !== null && text.includes(expectedInputValue),
      abort,
      `tool call card Input tab to show ${expectedInputValue}`,
    )

    const foldAt = await placeOf(line)
    await line.evaluate((element) => (element as HTMLElement).click())
    await waitDisclosureSettled("tool trace close disclosure to settle")
    assertStayed(foldAt, await placeOf(line), "closing tool trace")
    await waitFor(
      async () =>
        (await line.count()) === 1 ? line.getAttribute("aria-expanded") : null,
      (expanded) => expanded === "false",
      abort,
      "tool trace to fold again",
    )

    assert.deepEqual(window.errors(), [])
  },
)
