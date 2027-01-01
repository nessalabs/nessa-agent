import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import type { Engine } from "./browser-bookmark.ts"
import { projectChatInWindow } from "./linked-pages.ts"
import { filled, standInPhone } from "./simulators.ts"

export async function touchComesBack(
  engine: Engine,
  { world, people, abort }: CheckContext,
): Promise<void> {
  const phone = standInPhone()
  try {
    phone.losesTouch()
    await world.server.restart({ env: phone.env })
    const owner = await people.owner.app()
    const { page } = await people.owner.window(engine, { host: "desktop" })
    await page.setViewportSize({ width: 1280, height: 860 })
    phone.shows(await filled(page, 402, 874, "#ff8800"))
    await projectChatInWindow(page, owner, world.agent("codex"), "In the app.", abort)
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
    const said = () =>
      page.evaluate(() => (window as unknown as { said: string[] }).said.splice(0))

    const chat = page.locator(".project-tab-body > .project-chat")
    await chat.getByRole("button", { name: "Pane actions" }).first().click()
    await page.getByRole("menuitem", { name: "Open simulator" }).click()
    const big = page.locator('[data-companion-view="simulator"]')
    await big.getByRole("button", { name: "Start iPhone 17" }).click()
    const screen = big.locator('[role="application"][data-picture="shown"]')
    await screen.waitFor()
    assert.ok((await said()).length > 0, "it said that it was starting")

    const taps = () => phone.did().filter(({ type }) => type === "end").length
    await screen.click()
    await waitFor(
      async () => taps(),
      (count) => count === 1,
      abort,
      "the first tap to land",
    )

    phone.losesTouch()
    await screen.click()
    await waitFor(
      async () => (await said()).includes("Bringing touch back"),
      (isSaid) => isSaid,
      abort,
      "the screen to say that touch is coming back",
    )
    await screen.waitFor()
    assert.equal(taps(), 1, "the refused tap is not sent again")
    await screen.click()
    await waitFor(
      async () => taps(),
      (count) => count === 2,
      abort,
      "a tap to land with nothing pressed in between",
    )
    assert.equal(await big.getByText(/repair/i).count(), 0)
  } finally {
    phone.remove()
  }
}
