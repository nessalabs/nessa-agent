import assert from "node:assert/strict"
import { fileURLToPath } from "node:url"
import {
  waitFor,
  type CheckContext,
  type WindowEngine,
  type World,
} from "../src/index.ts"
import { createChatInWindow } from "./pages/workspace.ts"

const FILM = fileURLToPath(
  new URL("./fixtures/chat-video/walkthrough.webm", import.meta.url),
)
const FILM_NAME = "walkthrough.webm"
const FILM_SECONDS = 4
const FILM_WIDTH = 160

const EMPTY_BYTES = 10 * 1024 * 1024
const PAD_FILM = `{ cat '${FILM}'; printf '\\354\\001\\000\\000\\000\\000\\240\\000\\000'; head -c ${EMPTY_BYTES} /dev/zero; } > outputs/${FILM_NAME}`

async function publishFilm({
  world,
  people,
  abort,
  engine,
  padded = false,
}: {
  readonly world: World
  readonly people: CheckContext["people"]
  readonly abort: AbortSignal
  readonly engine: WindowEngine
  readonly padded?: boolean
}) {
  const client = await people.owner.app()
  const agent = world.agent("codex")
  const window = await people.owner.window(engine)
  const { page } = window
  await page.setViewportSize({ width: 1280, height: 860 })
  await createChatInWindow(
    page,
    client,
    agent,
    "open chat for a video",
    "video chat ready",
    abort,
  )

  await agent.queueTurn({
    steps: [
      {
        do: "run",
        script: `mkdir -p outputs && ${padded ? PAD_FILM : `cp '${FILM}' outputs/`}`,
        save: "made",
      },
      {
        do: "tool",
        title: "publish_file",
        call: {
          server: "nessa-agents",
          tool: "publish_file",
          arguments: { path: `outputs/${FILM_NAME}` },
        },
      },
      { do: "text", chunks: ["Here is what the change does."] },
      { do: "end" },
    ],
  })
  await page.getByRole("textbox", { name: "Message" }).first().fill("show me the change")
  await page.getByRole("button", { name: "Send", exact: true }).first().click()
  return window
}

export async function chatVideoPlays(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
) {
  const window = await publishFilm({ world, people, abort, engine })
  const { page } = window

  const card = page.locator(`[data-published-file="${FILM_NAME}"]`)
  const film = card.locator("video")
  const loaded = (video: HTMLVideoElement) => ({
    duration: video.duration,
    paused: video.paused,
    at: video.currentTime,
    width: video.videoWidth,
  })
  await waitFor(
    async () => ((await film.count()) === 1 ? film.evaluate(loaded) : null),
    (now) => now !== null && now.width === FILM_WIDTH,
    abort,
    "the published video to load in its card",
  )
  const still = await film.evaluate(loaded)
  assert.equal(still.paused, true, "a video waits for the person")
  assert.equal(still.at, 0)
  assert.ok(Math.abs(still.duration - FILM_SECONDS) < 0.2, `${still.duration} s long`)

  const box = await page.evaluate((cardAt: string) => {
    const column = document.querySelector(".workspace-transcript")
    const shown = document.querySelector(cardAt)
    const player = shown?.querySelector("video")
    if (!column || !shown || !player) return null
    const outer = column.getBoundingClientRect()
    const inner = shown.getBoundingClientRect()
    const { width, height } = player.getBoundingClientRect()
    return {
      left: inner.left - outer.left,
      right: outer.right - inner.right,
      width,
      height,
    }
  }, `[data-published-file="${FILM_NAME}"]`)
  assert.ok(box && box.left >= -0.5 && box.right >= -0.5, JSON.stringify(box))
  assert.ok(Math.abs(box.width / box.height - 16 / 9) < 0.02, JSON.stringify(box))

  await film.evaluate((video: HTMLVideoElement) => {
    video.currentTime = 3
  })
  await waitFor(
    () => film.evaluate((video: HTMLVideoElement) => [video.seeking, video.currentTime]),
    ([seeking, at]) => seeking === false && at === 3,
    abort,
    "the video to move to second 3",
  )
  await film.evaluate((video: HTMLVideoElement) => video.play())
  await waitFor(
    () => film.evaluate((video: HTMLVideoElement) => video.ended),
    (ended) => ended,
    abort,
    "the video to play to its end",
  )
  assert.deepEqual(window.errors(), [])
}

export async function chatVideoInOutputs(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
) {
  const window = await publishFilm({ world, people, abort, engine })
  const { page } = window

  await page.locator("[data-chat-context-button]").first().click()
  const row = page.locator(".chat-context-output-open", { hasText: FILM_NAME })
  await row.click()
  const outputs = page.locator("[data-outputs-view]")
  const listed = outputs.locator(`[data-output-row="${FILM_NAME}"]`)
  await waitFor(
    async () =>
      (await listed.count()) === 1 ? await listed.first().textContent() : null,
    (text) => text?.includes("Video") === true,
    abort,
    "Outputs to list the file as a video",
  )
  assert.equal(await listed.locator('[data-file-kind="video"]').count(), 1)
  await waitFor(
    async () =>
      (await outputs.locator("video").count()) === 1
        ? outputs.locator("video").evaluate((video: HTMLVideoElement) => video.videoWidth)
        : 0,
    (width) => width === FILM_WIDTH,
    abort,
    "Outputs to load the video",
  )
  const film = outputs.locator("video")
  await film.evaluate((video: HTMLVideoElement) => video.play())
  await waitFor(
    () => film.evaluate((video: HTMLVideoElement) => video.ended),
    (ended) => ended,
    abort,
    "the video to play to its end in Outputs",
  )
  assert.deepEqual(window.errors(), [])
}

const LINES = Array.from({ length: 400 }, (_, line) => `Line ${line} of the notes.\n\n`)

export async function chatVideoOutOfSight(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
) {
  const window = await publishFilm({ world, people, abort, engine })
  const { page } = window
  const film = page.locator(`[data-published-file="${FILM_NAME}"] video`)
  await waitFor(
    async () =>
      (await film.count()) === 1
        ? film.evaluate((video: HTMLVideoElement) => video.videoWidth)
        : 0,
    (width) => width === FILM_WIDTH,
    abort,
    "the published video to load",
  )
  for (const part of ["one", "two", "three"]) {
    await world.agent("codex").queueTurn({
      steps: [
        { do: "text", chunks: [LINES.join(""), `End of part ${part}.`] },
        { do: "end" },
      ],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill(`part ${part}`)
    await page.getByRole("button", { name: "Send", exact: true }).first().click()
    if (part === "one")
      await film.evaluate((video: HTMLVideoElement) => {
        video.loop = true
        video.dataset.started = "yes"
        return video.play()
      })
    await waitFor(
      () => page.getByText(`End of part ${part}.`).count(),
      (count) => count > 0,
      abort,
      `part ${part} to arrive`,
    )
  }
  const state = await film.evaluate((video: HTMLVideoElement) => ({
    same: video.dataset.started,
    paused: video.paused,
    away: innerHeight + video.getBoundingClientRect().bottom,
  }))
  assert.equal(state.same, "yes", "the video is the one that was started")
  assert.equal(state.paused, false, "the video goes on")
  assert.ok(state.away < 0, `the video is over a screen above: ${JSON.stringify(state)}`)
  await film.evaluate((video: HTMLVideoElement) => video.pause())
  assert.deepEqual(window.errors(), [])
}

export async function largeVideoStartsAfterPlay(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
) {
  const window = await publishFilm({ world, people, abort, engine, padded: true })
  const { page } = window
  const card = page.locator(`[data-published-file="${FILM_NAME}"]`)
  const play = card.getByRole("button", { name: `Play ${FILM_NAME}` })
  await play.waitFor()
  assert.equal(await card.locator("video").count(), 0, "nothing is read before Play")
  const tall = async () => Math.round((await card.boundingBox())?.height ?? 0)
  const height = await tall()
  await play.focus()
  await page.keyboard.press("Enter")
  await card.getByRole("status").filter({ hasText: "Loading video…" }).waitFor()
  const focused = () =>
    page.evaluate(() => document.activeElement?.getAttribute("aria-label"))
  assert.equal(await focused(), `${FILM_NAME} player`)
  assert.equal(await tall(), height, "the card keeps its height")
  await waitFor(
    async () =>
      (await card.locator("video").count()) === 1
        ? card.locator("video").evaluate((video: HTMLVideoElement) => video.currentTime)
        : 0,
    (at) => at > 0.5,
    abort,
    "the video to start by itself after it arrives",
  )
  assert.equal(await focused(), `${FILM_NAME} player`)
  assert.equal(await tall(), height, "the card keeps its height")
  assert.deepEqual(window.errors(), [])
}
