import { expect, it } from "vitest"
import { signInProvider } from "./recovery"

it("offers the card for every agent Nessa runs and nothing else", () => {
  for (const agent of ["claude", "codex", "opencode", "kiro"])
    expect(signInProvider(agent)).toBe(agent)
  for (const agent of [undefined, "", "custom", "toString", "__proto__"])
    expect(signInProvider(agent)).toBeUndefined()
})
