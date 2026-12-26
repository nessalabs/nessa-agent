import { expect, it } from "vitest"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { cloudAddressOf } from "./general-tabs"

const page = {
  kind: "browser",
  id: "page",
  url: "http://localhost:3000/",
  title: null,
} as const
const origin = qualifyEntityId("cloud", "chat")

it("[BROWSERMARK-009] calls a page passing only in a cloud chat and on this computer", () => {
  expect(cloudAddressOf({ ...page, origin })).toBe(page.url)
  expect(cloudAddressOf({ ...page, origin: "chat" })).toBeNull()
  expect(cloudAddressOf(page)).toBeNull()
  expect(cloudAddressOf({ ...page, origin, url: "https://docs.test/" })).toBeNull()
  const url = "http://127.0.0.1:61721/"
  expect(cloudAddressOf({ ...page, url, cloud: page.url })).toBe(page.url)
})
