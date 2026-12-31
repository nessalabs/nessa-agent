import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { STEP_MS } from "../turns/turns.ts"
import { openPageChat } from "./page-chat.ts"
import { say } from "./steps/artifacts.ts"

const HOUR_MS = 60 * 60 * 1_000
const placeTime = (ms: number) => `${new Date(ms).toISOString().slice(0, 19)}+00:00`

const showView = (view: Record<string, unknown>) => ({
  do: "tool" as const,
  title: "Show a view",
  call: { server: "nessa-agents", tool: "show_view", arguments: view },
})

export async function weatherAndFlight(
  context: CheckContext,
  engine: "chromium" | "webkit",
) {
  const chat = await openPageChat(context, engine)
  const { window, panel, errors, ask } = chat
  const both = (check: (page: typeof panel) => Promise<unknown>) =>
    Promise.all([window, panel].map(check))
  try {
    const now = context.world.clock.wallNow()
    const thisHour = now - (now % HOUR_MS)
    await ask("will I get wet biking home?", [
      showView({
        kind: "weather",
        weather: {
          place: "Vancouver",
          unit: "C",
          hours: ["cloudy", "cloudy", "rain", "heavy_rain"].map((sky, index) => ({
            at: placeTime(thisHour + index * HOUR_MS),
            temperature: 9 - index,
            sky,
          })),
        },
        fallback: "Rain later in Vancouver.",
      }),
      say("Leave soon and you’ll stay dry."),
    ])
    await both(async (page) => {
      const card = page.locator("[data-weather=open]")
      await card.getByText(/^Cloudy at /).waitFor({ timeout: STEP_MS })
      const pictures = card.locator("canvas")
      const canDraw = await page.evaluate(
        () => document.createElement("canvas").getContext("webgl") !== null,
      )
      if (canDraw) await pictures.waitFor({ timeout: STEP_MS })
      else assert.equal(await pictures.count(), 0)
      const hours = card.getByRole("button")
      assert.equal(await hours.count(), 4)
      await hours.nth(3).click()
      await card.getByText(/^Heavy rain at /).waitFor({ timeout: STEP_MS })
      await card.getByText(/^6°/).waitFor({ timeout: STEP_MS })
    })

    await window.evaluate(() => localStorage.setItem("nessa.desktop.motion", "reduced"))
    await panel
      .locator('html[data-motion="reduced"]')
      .waitFor({ state: "attached", timeout: STEP_MS })

    const flight = (status: string) => ({
      kind: "flight",
      flight: {
        who: "Maya",
        number: "AC 121",
        from: { code: "YVR", city: "Vancouver" },
        to: { code: "YYZ", city: "Toronto" },
        departs: placeTime(now - 2 * HOUR_MS),
        lands: placeTime(now + 2 * HOUR_MS),
        gate: "B22",
        status,
      },
      fallback: "Maya’s flight.",
    })
    await ask("when does Maya land?", [
      showView(flight("on_time")),
      say("In about two hours."),
    ])
    await both((page) =>
      page
        .locator("[data-flight=underway]")
        .getByText(/^Lands in (2 h|1 h 5\d min)$/)
        .waitFor({ timeout: STEP_MS }),
    )
    const shown = (await chat.view()).messages
      .flatMap(({ views }) => views ?? [])
      .find(({ kind }) => kind === "flight")
    assert.ok(shown)
    await ask("did they land?", [
      showView({ ...flight("landed"), viewId: shown.viewId, ifRevision: 1 }),
      say("Yes."),
    ])
    await both((page) =>
      page
        .locator("[data-flight=landed]")
        .getByText("Maya landed", { exact: true })
        .waitFor({ timeout: STEP_MS }),
    )
    await both(async (page) =>
      assert.equal(await page.locator("[data-flight] canvas").count(), 0),
    )
    assert.deepEqual(errors, [])
  } finally {
    await chat.close()
  }
}
