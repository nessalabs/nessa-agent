import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const SESSION_LIST = ".workspace-list"
const MENU_ITEM = '[role^="menuitem"]'

function sessionRowMenuMatches(words: readonly string[]): boolean {
  const expected = ["Rename", words[1] === "Unpin" ? "Unpin" : "Pin", "Remind me", "Fork"]
  expected.push("Start side chat")
  if (words.includes("Open simulator")) expected.push("Open simulator")
  expected.push("Copy link")
  if (words.includes("Share…")) expected.push("Share…")
  expected.push("Archive", "Delete…")
  return (
    words.length === expected.length && words.every((word, i) => word === expected[i])
  )
}

function focusedRow(page: Page): Promise<string | null> {
  return page.evaluate(() =>
    document.activeElement?.closest(".workspace-list")
      ? document.activeElement.getAttribute("data-session-row")
      : null,
  )
}

async function openId(page: Page): Promise<string | null> {
  const open = page.locator(`${SESSION_LIST} [data-session-row][data-selected]`).first()
  return (await open.count()) > 0 ? open.getAttribute("data-session-row") : null
}

async function quietRow(page: Page, abort: AbortSignal): Promise<Locator> {
  const row = page
    .locator(`${SESSION_LIST} [data-session-row]:not([data-selected])`)
    .first()
  await waitFor(
    () => row.count(),
    (count) => count > 0,
    abort,
    "a non-selected session row to be present",
  )
  return row
}

async function openMore(page: Page, row: Locator, abort: AbortSignal): Promise<void> {
  await row.hover()
  await row.locator('[data-session-action="more"]').click()
  await waitFor(
    () => page.locator(MENU_ITEM).count(),
    (count) => count > 0,
    abort,
    "session row More menu to open",
  )
}

type RowParts = {
  readonly time: boolean
  readonly buttons: readonly {
    readonly action: string | null
    readonly width: number
    readonly height: number
  }[]
}

function readRowParts(row: Locator): Promise<RowParts> {
  return row.evaluate((element) => {
    const shown = (node: Element | null) =>
      node !== null && node.getBoundingClientRect().width > 0
    return {
      time: shown(element.querySelector("time")),
      buttons: Array.from(element.querySelectorAll("[data-session-action]"))
        .filter(shown)
        .map((button) => {
          const box = button.getBoundingClientRect()
          return {
            action: button.getAttribute("data-session-action"),
            width: box.width,
            height: box.height,
          }
        }),
    }
  })
}

export default story(
  {
    rule: "SESSROW-001",
    scenario: "session-row-hover-more-rename-pin-delete-archive-and-swipe",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page

    const ids: string[] = []
    for (let i = 0; i < 5; i += 1) {
      const conversationId = randomUUID()
      ids.push(conversationId)
      await agent.queueTurn({
        steps: [{ do: "text", chunks: [`row reply ${i}`] }, { do: "end" }],
      })
      await newChat(client, { sessionId: conversationId, agent: agent.kind })
      await sendText(client, conversationId, `session row check ${i}`)
      await waitFor(
        async () => {
          const view = await client.sessions.get({ sessionId: conversationId })
          return view.messages.some((message) => message.status === "completed")
        },
        (done) => done,
        abort,
        `seed chat ${i} to settle`,
      )
    }

    await waitFor(
      () => page.locator(`${SESSION_LIST} [data-session-row]`).count(),
      (count) => count >= 5,
      abort,
      "seeded session rows to render",
    )
    await chatRow(page, ids[0]).first().click()
    await waitFor(
      () => openId(page),
      (id) => id === ids[0],
      abort,
      "first seeded chat to be selected",
    )

    const hoverTarget = await quietRow(page, abort)
    await page.mouse.move(0, 0)
    const away = await waitFor(
      () => readRowParts(hoverTarget),
      ({ time }) => time,
      abort,
      "the time to show away from the row",
    )
    assert.equal(away.buttons.length, 0, "buttons hidden away from the row")
    await hoverTarget.hover()
    const under = await readRowParts(hoverTarget)
    assert.equal(under.time, false, "time hides under pointer")
    assert.equal(
      under.buttons.map((each) => each.action).join(","),
      "archive,more",
      "hover exposes archive and more buttons",
    )
    for (const button of under.buttons) {
      assert.equal(Math.round(button.width), 26, `${button.action} width is 26px`)
      assert.equal(Math.round(button.height), 26, `${button.action} height is 26px`)
    }

    const moreTarget = await quietRow(page, abort)
    const moreId = await moreTarget.getAttribute("data-session-row")
    assert.ok(moreId, "more target row has data-session-row")
    await openMore(page, moreTarget, abort)
    const words = await page.locator(MENU_ITEM).allInnerTexts()
    assert.ok(
      sessionRowMenuMatches(words),
      `More menu items match expected contract, got ${JSON.stringify(words)}`,
    )
    assert.equal(
      await moreTarget.getAttribute("data-actions"),
      "true",
      "row keeps actions visible while More menu is open",
    )

    await page.getByRole("menuitem", { name: "Rename" }).click()
    const renameField = moreTarget.locator("[data-session-rename]")
    await waitFor(
      () => renameField.count(),
      (count) => count === 1,
      abort,
      "inline rename input to open",
    )
    assert.equal(
      await renameField.evaluate((input) => input === document.activeElement),
      true,
      "rename input takes focus",
    )
    await renameField.fill("Rain plan")
    await page.keyboard.press("Enter")
    await waitFor(
      () => renameField.count(),
      (count) => count === 0,
      abort,
      "Enter to close inline rename input",
    )
    const label = chatRow(page, moreId).locator(".desktop-list-row-label")
    await waitFor(
      async () => ((await label.count()) > 0 ? label.innerText() : ""),
      (text) => text === "Rain plan",
      abort,
      "renamed title Rain plan to persist",
    )
    await waitFor(
      () => focusedRow(page),
      (id) => id === moreId,
      abort,
      "Enter after rename to return focus to the row",
    )

    await openMore(page, chatRow(page, moreId).first(), abort)
    await page.evaluate(() => {
      const state = {
        frames: [] as { x: number; y: number; state: string | undefined }[],
        done: false,
      }
      ;(window as unknown as { __pinMenuWatch?: typeof state }).__pinMenuWatch = state
      let start: number | undefined
      const tick = (now: number) => {
        if (start === undefined) start = now
        for (const menu of Array.from(document.querySelectorAll('[role="menu"]'))) {
          const box = menu.getBoundingClientRect()
          if (Number(getComputedStyle(menu).opacity) > 0) {
            state.frames.push({
              x: box.x,
              y: box.y,
              state: (menu as HTMLElement).dataset.state,
            })
          }
        }
        if (now - start < 400) requestAnimationFrame(tick)
        else state.done = true
      }
      requestAnimationFrame(tick)
    })
    await page.getByRole("menuitem", { name: /^(Pin|Unpin)$/ }).click()
    await waitFor(
      () =>
        page.evaluate(
          () =>
            (window as unknown as { __pinMenuWatch?: { done: boolean } }).__pinMenuWatch
              ?.done === true,
        ),
      (done) => done,
      abort,
      "Pin menu animation watch to finish",
    )
    const pinFrames = await page.evaluate(
      () =>
        (
          window as unknown as {
            __pinMenuWatch?: { frames: { x: number; y: number }[] }
          }
        ).__pinMenuWatch?.frames ?? [],
    )
    assert.equal(
      pinFrames.some((frame) => frame.x < 16 && frame.y < 16),
      false,
      "Pin does not paint a detached menu at top-left",
    )
    await waitFor(
      () => page.locator(MENU_ITEM).count(),
      (count) => count === 0,
      abort,
      "Pin to close the More menu",
    )
    await waitFor(
      () => focusedRow(page),
      (id) => id === moreId,
      abort,
      "Pin to return focus to the row",
    )

    const deleteTarget = await quietRow(page, abort)
    const deleteId = await deleteTarget.getAttribute("data-session-row")
    assert.ok(deleteId, "delete target row has data-session-row")
    const askDelete = async () => {
      await openMore(page, chatRow(page, deleteId).first(), abort)
      await page.getByRole("menuitem", { name: "Delete…" }).click()
      await waitFor(
        () => page.locator("[data-delete-session]").count(),
        (count) => count > 0,
        abort,
        "delete confirmation dialog to open",
      )
    }
    await askDelete()
    await page.getByRole("button", { name: "Cancel" }).click()
    await waitFor(
      () => page.locator("[data-delete-session]").count(),
      (count) => count === 0,
      abort,
      "Cancel to close delete dialog",
    )
    assert.equal(await chatRow(page, deleteId).count(), 1, "Cancel keeps the row")
    await waitFor(
      () => focusedRow(page),
      (id) => id === deleteId,
      abort,
      "Cancel to return focus to the row",
    )

    await openMore(page, chatRow(page, deleteId).first(), abort)
    await page
      .locator('[role="menu"]')
      .first()
      .evaluate((element) =>
        Promise.all(element.getAnimations().map((each) => each.finished)),
      )
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )
    assert.ok(
      (await page.locator(MENU_ITEM).count()) > 0,
      "More menu stays open after a cancelled delete",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(MENU_ITEM).count(),
      (count) => count === 0,
      abort,
      "Escape to close More menu",
    )

    await askDelete()
    await page.locator('[data-delete-action="confirm"]').click()
    await waitFor(
      () => chatRow(page, deleteId).count(),
      (count) => count === 0,
      abort,
      "Confirm delete to remove the row",
    )
    await waitFor(
      () => focusedRow(page),
      (id) => id !== null && id !== deleteId,
      abort,
      "Delete to move focus to a remaining row",
    )

    const archiveRow = await quietRow(page, abort)
    const archiveId = await archiveRow.getAttribute("data-session-row")
    assert.ok(archiveId, "archive row has data-session-row")
    const selectedBefore = await openId(page)
    await archiveRow.hover()
    await archiveRow.locator('[data-session-action="archive"]').click()
    await waitFor(
      () => chatRow(page, archiveId).count(),
      (count) => count === 0,
      abort,
      "hover Archive button to remove the row",
    )
    assert.equal(
      await openId(page),
      selectedBefore,
      "archiving a quiet row does not change the open session",
    )

    const menuArchiveRow = await quietRow(page, abort)
    const menuArchiveId = await menuArchiveRow.getAttribute("data-session-row")
    assert.ok(menuArchiveId, "menu archive row has data-session-row")
    await openMore(page, menuArchiveRow, abort)
    await page.getByRole("menuitem", { name: "Archive" }).click()
    await waitFor(
      () => chatRow(page, menuArchiveId).count(),
      (count) => count === 0,
      abort,
      "More -> Archive to remove the row",
    )
    await waitFor(
      () => focusedRow(page),
      (id) => id !== null && id !== menuArchiveId,
      abort,
      "More -> Archive to move focus to a remaining row",
    )

    const swipeRow = await quietRow(page, abort)
    const swipeId = await swipeRow.getAttribute("data-session-row")
    assert.ok(swipeId, "swipe row has data-session-row")
    const openBeforeSwipe = await openId(page)
    const rowCountBefore = await page
      .locator(`${SESSION_LIST} [data-session-row]`)
      .count()
    const box = await swipeRow.boundingBox()
    assert.ok(box, "swipe row has measurable bounding box")

    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.down()
    await waitFor(
      () => page.locator(".split-panes-ghost[data-drag-waiting]").count(),
      (count) => count > 0,
      abort,
      "mouse down on row to arm drag ghost",
    )
    await page.mouse.move(box.x + 20, box.y + box.height / 2, { steps: 8 })
    await waitFor(
      () => page.locator(".split-panes-ghost:not([data-drag-waiting])").count(),
      (count) => count > 0,
      abort,
      "mouse move to activate drag ghost",
    )
    const draggedX = (await chatRow(page, swipeId).first().boundingBox())?.x ?? NaN
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 4 })
    await page.mouse.up()
    assert.ok(Math.abs(draggedX - box.x) <= 1, "mouse drag does not slide the row")
    await page.keyboard.press("Escape")

    await chatRow(page, swipeId).first().click({ button: "right" })
    await waitFor(
      () => page.locator(MENU_ITEM).count(),
      (count) => count > 0,
      abort,
      "right-click on row to open context menu",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(MENU_ITEM).count(),
      (count) => count === 0,
      abort,
      "Escape to close context menu",
    )

    const gestures: readonly [string, readonly number[]][] = [
      ["a swipe left", [40, 40, 40]],
      [
        "a long swipe left",
        [3, 6, 9, ...Array.from({ length: 30 }, (_, at) => (at % 2 ? 9 : 11))],
      ],
      ["a swipe right", [-40, -40, -40]],
    ]
    for (const [label, deltas] of gestures) {
      const target = chatRow(page, swipeId).first()
      await target.hover()
      await target.evaluate((element, list) => {
        for (const deltaX of list) {
          element.dispatchEvent(
            new WheelEvent("wheel", { deltaX, bubbles: true, cancelable: true }),
          )
        }
      }, deltas)
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      )
      assert.equal(await target.count(), 1, `${label} did not remove the row`)
      const currentX = (await target.boundingBox())?.x ?? NaN
      assert.ok(Math.abs(currentX - box.x) <= 1, `${label} did not move the row`)
      const uncovered = await target
        .locator("xpath=..")
        .locator('[data-slot*="swipe"]')
        .count()
      assert.equal(uncovered, 0, `${label} uncovered no swipe actions`)
      assert.equal(await openId(page), openBeforeSwipe, `${label} opened no row`)
    }
    assert.equal(
      await page.locator(`${SESSION_LIST} [data-session-row]`).count(),
      rowCountBefore,
      "swipes left row count unchanged",
    )

    assert.deepEqual(opened.errors(), [])
  },
)
