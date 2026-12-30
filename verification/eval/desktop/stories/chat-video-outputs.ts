import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { FILM_NAME, FILM_WIDTH, publishFilm } from "../chat-video.ts"

export default story(
  {
    rule: "CHATVIDEO-005",
    scenario: "outputs-lists-and-plays-a-video",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const window = await publishFilm({ world, people, abort })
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
          ? outputs
              .locator("video")
              .evaluate((video: HTMLVideoElement) => video.videoWidth)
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
  },
)
