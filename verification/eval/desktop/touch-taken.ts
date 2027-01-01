import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import type { Page } from "playwright"
import type { Engine } from "./browser-bookmark.ts"
import { projectChatInWindow } from "./linked-pages.ts"
import { filled, standInPhone } from "./simulators.ts"

type Phone = ReturnType<typeof standInPhone>

const taps = (phone: Phone) => phone.did().filter(({ type }) => type === "end").length
const ownTaps = (phone: Phone) =>
  phone.did().filter(({ hand }) => String(hand).startsWith("up ")).length

const lands = (read: () => number, wanted: number, abort: AbortSignal, what: string) =>
  waitFor(
    async () => read(),
    (count) => count === wanted,
    abort,
    what,
  )

async function startedPhone(
  engine: Engine,
  { world, people, abort }: CheckContext,
  phone: Phone,
) {
  await world.server.restart({ env: phone.env })
  const owner = await people.owner.app()
  const { page } = await people.owner.window(engine, { host: "desktop" })
  await page.setViewportSize({ width: 1280, height: 860 })
  phone.shows(await filled(page, 402, 874, "#ff8800"))
  await projectChatInWindow(page, owner, world.agent("codex"), "In the app.", abort)
  const said = await listening(page)
  const chat = page.locator(".project-tab-body > .project-chat")
  await chat.getByRole("button", { name: "Pane actions" }).first().click()
  await page.getByRole("menuitem", { name: "Open simulator" }).click()
  const big = page.locator('[data-companion-view="simulator"]')
  await big.getByRole("button", { name: "Start iPhone 17" }).click()
  const screen = big.locator('[role="application"][data-picture="shown"]')
  await screen.waitFor()
  assert.ok((await said()).length > 0, "it said that it was starting")
  return { big, screen, said }
}

async function listening(page: Page) {
  await page.evaluate(() => {
    const said: string[] = []
    Object.assign(window, { said })
    const look = () => {
      const words = document.querySelector(
        '[data-companion-view="simulator"] .phone-starting',
      )?.textContent
      if (words && said.at(-1) !== words) said.push(words)
    }
    new MutationObserver(look).observe(document.body, {
      childList: true,
      subtree: true,
      characterData: true,
    })
  })
  return () =>
    page.evaluate(() => (window as unknown as { said: string[] }).said.splice(0))
}

export async function touchComesBack(
  engine: Engine,
  context: CheckContext,
): Promise<void> {
  const { abort } = context
  const phone = standInPhone()
  try {
    phone.losesTouch()
    const { big, screen, said } = await startedPhone(engine, context, phone)
    await screen.click()
    await lands(() => taps(phone), 1, abort, "the first tap to land")

    phone.losesTouch()
    await screen.click()
    await waitFor(
      async () => (await said()).includes("Bringing touch back"),
      (isSaid) => isSaid,
      abort,
      "the screen to say that touch is coming back",
    )
    await screen.waitFor()
    assert.equal(taps(phone), 1, "the refused tap is not sent again")
    await screen.click()
    await lands(() => taps(phone), 2, abort, "a tap to land with nothing pressed between")
    assert.equal(await big.getByText(/repair/i).count(), 0)
  } finally {
    phone.remove()
  }
}

export async function touchGoesOn(engine: Engine, context: CheckContext): Promise<void> {
  const { abort } = context
  const phone = standInPhone("iPhone 17", { takesOwnHand: true })
  try {
    const { screen, said } = await startedPhone(engine, context, phone)
    await screen.click()
    await lands(() => taps(phone), 1, abort, "the first tap to land")

    phone.losesTouch()
    await screen.click()
    await lands(() => ownTaps(phone), 1, abort, "the tap to land all the same")
    await screen.click()
    await lands(() => ownTaps(phone), 2, abort, "the next tap to land")
    assert.deepEqual(await said(), [], "the phone stayed on the screen")
    assert.equal(taps(phone), 1)
  } finally {
    phone.remove()
  }
}
