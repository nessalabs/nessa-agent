import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { FILM_NAME, FILM_WIDTH, publishFilm } from "../chat-video.ts"

const LINES = Array.from({ length: 400 }, (_, line) => `Line ${line} of the notes.\n\n`)

export default story(
  {
    rule: "CHATVIDEO-008",
    scenario: "a-started-video-goes-on-out-of-sight",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const window = await publishFilm({ world, people, abort })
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
    assert.ok(
      state.away < 0,
      `the video is over a screen above: ${JSON.stringify(state)}`,
    )
    await film.evaluate((video: HTMLVideoElement) => video.pause())
    assert.deepEqual(window.errors(), [])
  },
)
