import {
  selectionScreens,
  settleChat,
  turnOutcomesPage,
  costLimits,
  css,
} from "../shared.mjs"

export const screens = [
  ...selectionScreens,
  {
    name: "turn-outcomes",
    page: turnOutcomesPage("outcomes"),
    ready: costLimits.stop,
    scope: css.transcript,
    size: { width: 1280, height: 1400 },
    open: settleChat,
    check: async (page) => {
      const [words, button] = await page
        .locator(costLimits.stop)
        .first()
        .evaluate((row) =>
          [row.querySelector("span"), row.querySelector("button")].map((node) => {
            if (!node) return null
            const box = node.getBoundingClientRect()
            return box.top + box.height / 2
          }),
        )
      if (words === null) return ["the cost limit line has no words"]
      if (button === null) return ["the cost limit line has no Change limit button"]
      if (Math.abs(words - button) > 0.5)
        return [
          `the cost limit words sit ${(button - words).toFixed(1)}px off Change limit`,
        ]
      return []
    },
    sources: [
      "src/desktop/usage/ui/cost-limit-line.tsx",
      "src/desktop/workspace/ui/transcript/message.tsx",
      "src/desktop/workspace/ui/transcript/transcript.css",
    ],
  },
]
