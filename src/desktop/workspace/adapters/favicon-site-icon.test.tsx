import { renderToStaticMarkup } from "react-dom/server"
import { expect, it } from "vitest"
import { browserFavicons } from "../../browser/favicon-cache"
import { faviconSiteIcon } from "./favicon-site-icon"

const drawn = (href: string) =>
  renderToStaticMarkup(<>{faviconSiteIcon({ href, fallback: <i /> })}</>)

it("CHATIMG-006: a web step shows an icon the browser view already holds, and asks no site for one", () => {
  expect(drawn("https://secret.evil.example/page")).toBe("<i></i>")
  expect(drawn("https://")).toBe("<i></i>")
  browserFavicons.remember("https://known.example/", "data:image/png;base64,AA")
  expect(drawn("https://known.example/page")).toContain('src="data:image/png;base64,AA"')
})
