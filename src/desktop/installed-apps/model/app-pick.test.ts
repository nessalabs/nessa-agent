import { describe, expect, it } from "vitest"
import { longestAsk, pickAskOf } from "./app-pick"

describe("what a page may ask the person for (APPPICK-002)", () => {
  it.each([
    [{ kind: "folder" }],
    [{ kind: "folder", asks: "Where?", start: { machine: "local", path: "/code" } }],
    [{ kind: "folder", here: true }],
    [{ kind: "model" }],
    [{ kind: "account", service: "boat" }],
    [{ kind: "account", service: "modal" }],
    [{ kind: "account", service: "lambda" }],
    [{ kind: "access", to: "messages" }],
    [{ kind: "model", value: { provider: "anthropic", modelId: "m", level: "high" } }],
  ])("takes %j", (ask) => {
    expect(pickAskOf(ask)).toEqual(ask)
  })

  it.each([
    [undefined],
    [null],
    ["folder"],
    [{ kind: "file" }],
    [{ kind: "account" }],
    [{ kind: "access" }],
    [{ kind: "access", to: "accessibility" }],
    [{ kind: "access", to: "messages", quietly: true }],
    [{ kind: "account", service: "github" }],
    [{ kind: "account", service: "boat", key: "k" }],
    [{ kind: "folder", asks: " " }],
    [{ kind: "folder", asks: "a".repeat(longestAsk + 1) }],
    [{ kind: "folder", start: { path: "/code" } }],
    [{ kind: "folder", grant: true }],
    [{ kind: "folder", here: "yes" }],
    [{ kind: "model", value: { provider: "anthropic" } }],
    [{ kind: "model", value: { provider: "anthropic", modelId: "m", level: 3 } }],
  ])("refuses %j", (ask) => {
    expect(pickAskOf(ask)).toBeUndefined()
  })

  it("[APPPICK-007|test|unknown-service] refuses an account Nessa can't connect", () => {
    expect(pickAskOf({ kind: "account", service: "github" })).toBeUndefined()
    expect(pickAskOf({ kind: "account", service: "toString" })).toBeUndefined()
  })
})
