import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import { classes } from "../adapters/dom/marks"

it("[SPLITCHAT-004|unit|card-drawn-whole] draws what is carried over the whole window, so the titlebar row never cuts it", () => {
  const sheet = readFileSync(new URL("./split-panes.css", import.meta.url), "utf8")
  const body = (selector: string) => sheet.slice(sheet.indexOf(selector)).split("}")[0]
  const layer = body(`.${classes.layer} {`)
  expect(layer).toMatch(/inset:\s*0;/)
  expect(layer).toMatch(/overflow:\s*clip/)
  expect(layer).toMatch(/position:\s*fixed/)
  const carrier = body(`.${classes.carrier} {`)
  expect(carrier).toMatch(/position:\s*absolute/)
  expect(carrier).toMatch(/top:\s*0;/)
})
