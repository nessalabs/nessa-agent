import type { Locator, Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import { pickAccessMode } from "../../turns/pages/chat.ts"

export async function fullAccessLeavesNothingRed(
  page: Page,
  dock: Locator,
  abort: AbortSignal,
): Promise<void> {
  const seat = dock.locator(".desktop-composer-seat")
  await pickAccessMode(page, dock, "full", abort)
  await waitFor(
    () => seat.getAttribute("data-rising"),
    (rising) => rising === "",
    abort,
    "the shade to rise when full access is turned on",
  )
  await waitFor(
    () => seat.getAttribute("data-rising"),
    (rising) => rising === null,
    abort,
    "the shade to settle",
  )
  await waitFor(
    () =>
      seat.evaluate((element) =>
        ["::before", "::after"]
          .map((part) => getComputedStyle(element, part))
          .filter((part) => part.content !== "none" && part.content !== "normal")
          .every((part) => part.opacity === "0"),
      ),
    (gone) => gone,
    abort,
    "nothing red to stay under the composer while full access is on",
  )
}
