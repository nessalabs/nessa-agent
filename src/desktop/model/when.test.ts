import { expect, it } from "vitest"
import { ago, dayOf } from "./when"

const now = new Date(2026, 11, 23, 12).getTime()
const hour = 60 * 60_000

it("counts back for a week, then names the day", () => {
  expect(ago(now, now)).toBe("just now")
  expect(ago(now + hour, now)).toBe("just now")
  expect(ago(now - 2 * 60_000, now)).toBe("2m ago")
  expect(ago(now - 3 * hour, now)).toBe("3h ago")
  expect(ago(now - 49 * hour, now)).toBe("2d ago")
  expect(ago(now - 7 * 24 * hour, now)).toBe("Dec 16")
})

it("names the year only when it is another one", () => {
  expect(dayOf(new Date(2026, 10, 14).getTime(), now)).toBe("Nov 14")
  expect(dayOf(new Date(2023, 10, 14).getTime(), now)).toBe("Nov 14, 2023")
})
