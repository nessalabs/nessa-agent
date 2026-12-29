import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { FILM_NAME, FILM_SECONDS, FILM_WIDTH, publishFilm } from "../chat-video.ts"

export default story(
  {
    rule: "CHATVIDEO-002",
    scenario: "published-video-plays-in-the-chat",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const window = await publishFilm({ world, people, abort })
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

    const box = await page.evaluate(
      ([cardAt]) => {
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
      },
      [`[data-published-file="${FILM_NAME}"]`],
    )
    assert.ok(box && box.left >= -0.5 && box.right >= -0.5, JSON.stringify(box))
    assert.ok(Math.abs(box.width / box.height - 16 / 9) < 0.02, JSON.stringify(box))

    await film.evaluate((video: HTMLVideoElement) => {
      video.currentTime = 3
    })
    await waitFor(
      () =>
        film.evaluate((video: HTMLVideoElement) => [video.seeking, video.currentTime]),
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
  },
)
