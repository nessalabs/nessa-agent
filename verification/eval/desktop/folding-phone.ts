import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import type { Engine } from "./browser-bookmark.ts"
import { projectChatInWindow } from "./linked-pages.ts"
import { standInPhone } from "./simulators.ts"

const filled = async (page: Page, width: number, height: number, color: string) => {
  const made = await page.evaluate(
    ([wide, high, paint]) => {
      const canvas = document.createElement("canvas")
      canvas.width = wide
      canvas.height = high
      const pen = canvas.getContext("2d")
      if (!pen) throw new Error("nothing to draw with")
      pen.fillStyle = paint
      pen.fillRect(0, 0, wide, high)
      return canvas.toDataURL("image/jpeg", 1).split(",")[1] ?? ""
    },
    [width, height, color] as const,
  )
  return Buffer.from(made, "base64")
}

const colorAt = async (page: Page, x: number, y: number) => {
  const shot = await page.screenshot({
    clip: { x: Math.round(x), y: Math.round(y), width: 1, height: 1 },
    scale: "css",
  })
  return page.evaluate(async (data) => {
    const picture = new Image()
    picture.src = `data:image/png;base64,${data}`
    await picture.decode()
    const canvas = document.createElement("canvas")
    canvas.width = 1
    canvas.height = 1
    const pen = canvas.getContext("2d")
    pen?.drawImage(picture, 0, 0)
    const [red = 0, green = 0, blue = 0] = pen?.getImageData(0, 0, 1, 1).data ?? []
    if (Math.max(red, green, blue) - Math.min(red, green, blue) < 90) return "none"
    return red > blue ? "orange" : "blue"
  }, shot.toString("base64"))
}

const filmed = (page: Page) =>
  page.evaluate(async () => {
    const kept = (window as unknown as { videos: Blob[] }).videos.at(-1)
    if (!kept) return undefined
    const video = document.createElement("video")
    video.muted = true
    video.src = URL.createObjectURL(kept)
    await video.play()
    const canvas = document.createElement("canvas")
    const { videoWidth: width, videoHeight: height } = video
    canvas.width = width
    canvas.height = height
    const pen = canvas.getContext("2d")
    const colorAt = (x: number, y: number) => {
      const [red = 0, green = 0, blue = 0] =
        pen?.getImageData(x * width, y * height, 1, 1).data ?? []
      return red + green + blue < 60 ? "black" : red > blue ? "orange" : "blue"
    }
    const seen: string[] = []
    while (!video.ended) {
      pen?.drawImage(video, 0, 0)
      const now = `${colorAt(0.05, 0.5)} ${colorAt(0.5, 0.5)}`
      if (seen.at(-1) !== now) seen.push(now)
      await new Promise((resolve) => requestAnimationFrame(resolve))
    }
    return { width, height, seen }
  })

export async function personFolds(
  engine: Engine,
  { world, people, abort }: CheckContext,
): Promise<void> {
  const phone = standInPhone("iPhone Duo")
  try {
    await world.server.restart({ env: phone.env })
    const owner = await people.owner.app()
    const { page } = await people.owner.window(engine, { host: "desktop" })
    await page.setViewportSize({ width: 1280, height: 860 })
    phone.shows(await filled(page, 1398, 2034, "#ff8800"))
    phone.showsInside(await filled(page, 2007, 2853, "#0088ff"))
    await projectChatInWindow(page, owner, world.agent("codex"), "In the app.", abort)

    const chat = page.locator(".project-tab-body > .project-chat")
    await chat.getByRole("button", { name: "Pane actions" }).first().click()
    await page.getByRole("menuitem", { name: "Open simulator" }).click()
    const big = page.locator('[data-companion-view="simulator"]')
    await big.getByRole("button", { name: "Start iPhone Duo" }).click()
    const screen = big.getByRole("application", { name: "Screen of iPhone Duo" })
    await screen.waitFor()
    const seenOn = async (part: string) => {
      const box = await big.locator(`[data-part="${part}"] .fold-screen`).boundingBox()
      return box ? colorAt(page, box.x + box.width / 3, box.y + box.height / 3) : "none"
    }
    await waitFor(
      () => seenOn("outside"),
      (color) => color === "orange",
      abort,
      "the outer screen",
    )

    const tapAt = async (selector: string) => {
      const box = await big.locator(selector).boundingBox()
      assert.ok(box)
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 4)
    }
    const begun = () => phone.did().filter(({ type }) => type === "begin")
    await tapAt('[data-part="outside"] .fold-screen')
    await waitFor(
      async () => begun(),
      (all) => all.length === 1,
      abort,
      "a tap outside",
    )
    const outside = begun()[0]
    assert.ok(Math.abs(Number(outside?.x) - 0.5) < 0.01, "in the middle outside")
    assert.ok(Math.abs(Number(outside?.y) - 0.25) < 0.01, "a quarter down outside")

    await big.getByRole("button", { name: "Open", exact: true }).click()
    await waitFor(
      async () => `${await seenOn("left")} ${await seenOn("right")}`,
      (colors) => colors === "blue blue",
      abort,
      "both halves of the inner screen",
    )
    assert.equal(await seenOn("outside"), "none", "the outer screen is out of sight")
    await waitFor(
      async () => phone.did(),
      (did) => did.findLast(({ folded }) => folded !== undefined)?.folded === 180,
      abort,
      "the phone to be flat",
    )
    const slider = big.getByRole("slider", { name: "How far it is open" })
    assert.equal(await slider.inputValue(), "180")
    await tapAt('[data-part="right"] .fold-screen')
    await waitFor(
      async () => begun(),
      (all) => all.length === 2,
      abort,
      "a tap inside",
    )
    const inside = begun()[1]
    assert.ok(Math.abs(Number(inside?.x) - 0.25) < 0.01, "a quarter down inside")
    assert.ok(Math.abs(Number(inside?.y) - 0.25) < 0.01, "on the right half")

    await big.getByRole("button", { name: "Rotate" }).click()
    await waitFor(
      async () => phone.did(),
      (did) => did.some(({ turned }) => turned === "landscape_left"),
      abort,
      "the phone to turn",
    )
    await big.getByRole("button", { name: "Add a screenshot to the message" }).click()
    await big.getByText("Added to your message").waitFor()
    await page.getByRole("button", { name: "Remove iPhone Duo.png" }).first().waitFor()

    await page.evaluate(() => {
      const videos: Blob[] = []
      Object.assign(window, { videos })
      const urlOf = URL.createObjectURL.bind(URL)
      URL.createObjectURL = (made) => {
        if (made instanceof File && made.type.startsWith("video/")) videos.push(made)
        return urlOf(made)
      }
    })
    await big.getByRole("button", { name: "Record a video for the message" }).click()
    await big.locator(".phone-recording", { hasText: "0:01" }).waitFor()
    await big.getByRole("button", { name: "Closed", exact: true }).click()
    await big.locator(".phone-recording", { hasText: "0:03" }).waitFor()
    await big.getByRole("button", { name: "Stop recording" }).click()
    await page
      .getByRole("button", { name: /^Remove iPhone Duo\.(mp4|webm)$/ })
      .first()
      .waitFor()
    const video = await filmed(page)
    assert.deepEqual([video?.width, video?.height], [1_280, 1_280])
    assert.ok(video?.seen.at(0)?.endsWith("blue"), `began open: ${video?.seen}`)
    assert.ok(video?.seen.at(-1)?.endsWith("orange"), `ended closed: ${video?.seen}`)
    await big.getByRole("button", { name: "Send", exact: true }).first().click()
    const sent = big.locator(".workspace-bubble video").first()
    await sent.waitFor()
    const passed = await sent.evaluate(async (player: HTMLVideoElement) => {
      player.muted = true
      await player.play()
      await new Promise((done) =>
        player.addEventListener("timeupdate", done, { once: true }),
      )
      return player.currentTime
    })
    assert.ok(passed > 0, "the sent video plays")
  } finally {
    phone.remove()
  }
}
