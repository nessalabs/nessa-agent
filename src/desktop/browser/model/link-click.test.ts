import { expect, it } from "vitest"
import { answerLinkClick, type LinkClick } from "./link-click"

const plain: LinkClick = {
  href: "https://example.com/a",
  page: "tauri://localhost/index.html",
  download: false,
  handled: false,
  button: 0,
  command: false,
  otherModifier: false,
}

const flags = [false, true]

it("[LINKPOP-001|unit|every-click] answers every kind of click on every kind of link", () => {
  const links: readonly (readonly [string | null, string | null])[] = [
    ["https://example.com/a", "https://example.com/a"],
    ["http://localhost:3000/", "http://localhost:3000/"],
    ["tauri://localhost/settings", null],
    ["mailto:sam@example.com", null],
    ["javascript:alert(1)", null],
    ["file:///etc/hosts", null],
    ["not a link", null],
    [null, null],
  ]
  for (const [href, web] of links)
    for (const handled of flags)
      for (const download of flags)
        for (const command of flags)
          for (const otherModifier of flags)
            for (const button of [0, 1, 2]) {
              const answer = answerLinkClick({
                ...plain,
                href,
                handled,
                download,
                command,
                otherModifier,
                button,
              })
              const taken =
                web !== null && !handled && !download && !otherModifier && button === 0
              expect(answer).toEqual(
                taken
                  ? { kind: command ? "keep" : "preview", url: web }
                  : { kind: "leave" },
              )
            }
})

it("[LINKPOP-001|unit|own-page] leaves a link inside this app alone when the app is served over http", () => {
  const page = "http://localhost:1420/index.html"
  expect(
    answerLinkClick({ ...plain, page, href: "http://localhost:1420/#settings" }),
  ).toEqual({ kind: "leave" })
  expect(answerLinkClick({ ...plain, page })).toEqual({
    kind: "preview",
    url: plain.href,
  })
})
