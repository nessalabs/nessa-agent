import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"

export async function motionSettled(
  page: Page,
  abort: AbortSignal,
  what: string,
): Promise<void> {
  await waitFor(
    () =>
      page.evaluate(
        () =>
          document
            .getAnimations()
            .filter(
              (animation) =>
                animation.playState === "running" &&
                Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
            ).length,
      ),
    (running) => running === 0,
    abort,
    what,
  )
}
