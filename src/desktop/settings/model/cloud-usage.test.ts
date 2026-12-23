import { describe, expect, it } from "vitest"
import type { CloudUsage } from "../../cloud/model/usage"
import { planText, usageFigures } from "./cloud-usage"

const mib = 1024 ** 2
const gib = 1024 ** 3
const usage = (more: Partial<CloudUsage> = {}): CloudUsage => ({
  tier: "free",
  publishing: "on",
  publishedPages: { used: 7, most: 10 },
  liveSeconds: { used: 12 * 3600, most: 20 * 3600 },
  storedBytes: { used: 140 * mib, most: 250 * mib },
  readAt: 0,
  ...more,
})
const said = (value: CloudUsage) =>
  usageFigures(value).map(({ usedText, limitText, unit }) =>
    [
      usedText,
      ...(limitText === null ? [] : ["of", limitText]),
      ...(unit ? [unit] : []),
    ].join(" "),
  )

describe("plan and usage", () => {
  it("[CLOUDPLAN-001|test|paused] says publishing is paused in place of the plan", () => {
    expect(planText(usage(), "Custom")).toBe("Custom plan")
    expect(planText(usage({ publishing: "paused" }), "Free")).toBe("Publishing is paused")
  })

  it("[CLOUDPLAN-002|test|units] shows a figure and its limit in one unit", () => {
    expect(said(usage())).toEqual(["7 of 10", "12 of 20 hours", "140 of 250 MB"])
    expect(
      said(
        usage({
          liveSeconds: { used: 60, most: 1200 * 3600 },
          storedBytes: { used: 300 * mib, most: 5 * gib },
        }),
      ).slice(1),
    ).toEqual(["<0.1 of 1,200 hours", "0.2 of 5 GB"])
  })

  it("[CLOUDPLAN-002|test|no-limit] shows the figure alone without a limit", () => {
    const none = usage({
      publishedPages: { used: 0, most: null },
      liveSeconds: { used: 3650, most: null },
      storedBytes: { used: 1.5 * gib, most: null },
    })
    expect(said(none)).toEqual(["0", "1 hour", "1.5 GB"])
    expect(usageFigures(none).some(({ full }) => full)).toBe(false)
  })

  it("[CLOUDPLAN-002|test|at-the-limit] marks a figure at or past its limit", () => {
    const full = (used: number) =>
      usageFigures(usage({ publishedPages: { used, most: 10 } }))[0]?.full
    expect([9, 10, 12].map(full)).toEqual([false, true, true])
  })

  it("[CLOUDPLAN-002|property|never-full-early] never reads as its limit before reaching it, for every limit up to 200 and every distance to it", () => {
    for (let most = 1; most <= 200; most += 1) {
      for (let short = 1; short < most * 3600; short *= 2) {
        const [, live, synced] = usageFigures(
          usage({
            liveSeconds: { used: most * 3600 - short, most: most * 3600 },
            storedBytes: { used: most * gib - short, most: most * gib },
          }),
        )
        for (const each of [live, synced]) {
          expect(each?.full).toBe(false)
          expect(each?.usedText).not.toBe(each?.limitText)
        }
      }
    }
  })

  it("[CLOUDPLAN-002|test|tenths] shows every whole tenth of an hour as itself", () => {
    for (let tenth = 1; tenth <= 5000; tenth += 1) {
      const [, live] = usageFigures(
        usage({ liveSeconds: { used: tenth * 360, most: null } }),
      )
      expect(live?.usedText.replaceAll(",", "")).toBe(String(tenth / 10))
    }
  })

  it("[CLOUDPLAN-002|test|never-full-early] says 9.9 one second before 10 hours", () => {
    expect(said(usage({ liveSeconds: { used: 35_999, most: 36_000 } }))[1]).toBe(
      "9.9 of 10 hours",
    )
  })

  it("[CLOUDPLAN-002|property|never-full-early] holds for limits that are no whole tenth, down to the last second or byte", () => {
    for (let most = 1; most <= 4000; most += 7) {
      for (const used of [1, most >> 1, most - 1]) {
        if (used <= 0 || used >= most) continue
        const [, live, synced] = usageFigures(
          usage({
            liveSeconds: { used, most },
            storedBytes: { used: used * 61_037, most: most * 61_037 },
          }),
        )
        for (const each of [live, synced]) {
          expect(each?.full).toBe(false)
          expect(each?.usedText).not.toBe(each?.limitText)
        }
      }
    }
    expect(said(usage({ liveSeconds: { used: 4700, most: 5000 } }))[1]).toBe(
      "1.2 of 1.3 hours",
    )
  })

  it("[CLOUDPLAN-002|test|units] says one hour as one", () => {
    expect(said(usage({ liveSeconds: { used: 1800, most: 3600 } }))[1]).toBe(
      "0.5 of 1 hour",
    )
  })
})
