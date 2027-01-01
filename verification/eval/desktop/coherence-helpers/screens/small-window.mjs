import { css, keys } from "../shared.mjs"
import { screens as chat } from "./chat.mjs"
import { screens as decisions } from "./decisions.mjs"
import { screens as issues } from "./issues.mjs"

const smallest = { width: 800, height: 480 }

const known = [...chat, ...decisions, ...issues]

function shrunk(name, { then, sources = [], check }) {
  const screen = known.find((each) => each.name === name)
  if (!screen) throw new Error(`no screen is named ${name}`)
  return {
    ...screen,
    name: `smallest-${name}`,
    size: smallest,
    open: async (page) => {
      await page.setViewportSize(screen.size)
      await screen.open?.(page)
      await then?.(page)
      await page.setViewportSize(smallest)
      await page.waitForTimeout(600)
    },
    sources: [...screen.sources, ...sources],
    check,
  }
}

const reachable = (page, ...parts) =>
  page.evaluate(
    (selectors) =>
      selectors.flatMap((selector) => {
        const controls = [...document.querySelectorAll(selector)]
          .flatMap((part) => [...part.querySelectorAll("button, input")])
          .filter(
            (each) =>
              each.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
              !each.closest(":disabled, [inert], [aria-hidden=true]"),
          )
        if (controls.length === 0) return [`${selector} has nothing to press`]
        return controls.flatMap((each) => {
          const { left, right, top, bottom } = each.getBoundingClientRect()
          const control = each.closest("label") ?? each
          return [left + 6, right - 6].some(
            (x) => !control.contains(document.elementFromPoint(x, (top + bottom) / 2)),
          )
            ? [
                `"${each.ariaLabel ?? each.textContent.trim()}" is cut off or covered ` +
                  `at ${Math.round(left)}–${Math.round(right)}`,
              ]
            : []
        })
      }),
    parts,
  )

const apart = (page, one, other) =>
  page.evaluate(
    ([first, second]) => {
      const shown = (box, from) => {
        let { left, right } = box
        for (let each = from; each; each = each.parentElement) {
          if (getComputedStyle(each).overflowX === "visible") continue
          const edge = each.getBoundingClientRect()
          left = Math.max(left, edge.left)
          right = Math.min(right, edge.right)
        }
        return { left, right, top: box.top, bottom: box.bottom }
      }
      const drawn = (selector) =>
        [...document.querySelectorAll(selector)]
          .filter((each) => each.checkVisibility())
          .flatMap((each) => {
            const parts = []
            const nodes = document.createTreeWalker(each, NodeFilter.SHOW_ALL)
            while (nodes.nextNode()) {
              const node = nodes.currentNode
              const isText = node.nodeType === Node.TEXT_NODE
              if (!isText && !["svg", "IMG"].includes(node.nodeName)) continue
              const range = document.createRange()
              range.selectNode(node)
              parts.push(
                ...[...range.getClientRects()].map((box) =>
                  shown(box, node.parentElement),
                ),
              )
            }
            return parts
          })
          .filter((box) => box.right > box.left && box.bottom > box.top)
      const [firsts, seconds] = [drawn(first), drawn(second)]
      if (firsts.length === 0 || seconds.length === 0)
        return [`${first} or ${second} is not drawn`]
      const meet = firsts.some((a) =>
        seconds.some(
          (b) =>
            a.left < b.right - 1 &&
            b.left < a.right - 1 &&
            a.top < b.bottom - 1 &&
            b.top < a.bottom - 1,
        ),
      )
      return meet ? [`${first} runs into ${second}`] : []
    },
    [one, other],
  )

export const screens = [
  {
    ...shrunk("app-with-chats-services", {
      then: async (page) => {
        for (const view of ["[data-companion-view]", ".project-peek"]) {
          await page.keyboard.press("Escape")
          await page.locator(view).waitFor({ state: "detached" })
        }
        await page.keyboard.press(keys.settings)
        await page.locator(css.settingsCategory, { hasText: "Accounts" }).click()
        await page.locator(".settings-row .service-mark .mark-tile").first().waitFor()
      },
      sources: ["src/desktop/settings/ui/service-mark."],
      check: (page) =>
        apart(
          page,
          ".settings-row .service-mark",
          '.settings-row [data-slot="settings-row-label"]',
        ),
    }),
    name: "smallest-settings-accounts-after-services",
  },
  shrunk("chat-decisions-returned", {
    check: (page) =>
      apart(page, ".decisions-detail-meta", '[data-slot="focus-view-actions"] button'),
  }),
  shrunk("decisions-preview-held", {
    check: (page) => reachable(page, ".decision-pill-dock", ".decisions-view-bar"),
  }),
  shrunk("decisions-preview-transcript", {
    check: async (page) => [
      ...(await reachable(
        page,
        ".decision-pill-dock",
        ".decisions-view-bar",
        ".decisions-transcript",
      )),
      ...(await apart(page, ".decisions-view-crumb", ".decisions-view-step")),
    ],
  }),
  shrunk("issues-all-tasks", {
    check: (page) => reachable(page, ".issues-tabs-row"),
  }),
  shrunk("pull-request-code-diff", {
    check: (page) =>
      reachable(
        page,
        '[data-slot="changes-view-toolbar"]',
        '[data-slot="focus-view-actions"]',
      ),
  }),
  {
    ...shrunk("pull-request-code-diff", {
      check: (page) => reachable(page, ".gh-buckets"),
    }),
    name: "smallest-pull-request-filters",
    open: async (page) => {
      await page.getByLabel("Show places").first().click()
      await page
        .getByRole("button", { name: /^Issues/ })
        .first()
        .click()
      await page.getByRole("button", { name: "Pull requests" }).click()
      await page.locator(".gh-buckets").waitFor()
    },
  },
]
