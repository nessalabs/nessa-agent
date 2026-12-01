/**
 * These run under `pnpm lint:rules`, beside the other rule tests, for the same
 * reason: a rule tester needs ESLint itself.
 */
import test from "node:test"
import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"

import { oneSurface } from "./one-surface.mjs"

const tester = new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    ecmaVersion: "latest",
    sourceType: "module",
    parserOptions: { ecmaFeatures: { jsx: true } },
  },
})

const run = (cases) => tester.run("one-surface", oneSurface, cases)

test("a region hidden by hand is refused", () => {
  run({
    valid: [],
    invalid: [
      { code: `content.setAttribute("inert", "")`, errors: [{ messageId: "direct" }] },
      { code: `content?.removeAttribute("inert")`, errors: [{ messageId: "direct" }] },
      { code: `content.toggleAttribute("inert", on)`, errors: [{ messageId: "direct" }] },
      { code: `content.inert = true`, errors: [{ messageId: "direct" }] },
      {
        code: `content.setAttribute("data-under-cover", "")`,
        errors: [{ messageId: "direct" }],
      },
    ],
  })
})

test("covering through coverRegion, and a folded column's inert prop, pass", () => {
  run({
    valid: [
      { code: `const lift = coverRegion(content)` },
      { code: `const list = <div inert={!open} />` },
      { code: `node.setAttribute("data-overview-covered", "")` },
      { code: `const on = content.inert` },
    ],
    invalid: [],
  })
})

test("a view transition of its own is refused", () => {
  run({
    valid: [{ code: `switchSurface(() => setTheme(next))` }],
    invalid: [
      {
        code: `document.startViewTransition(() => update())`,
        errors: [{ messageId: "transition" }],
      },
      {
        code: `page.startViewTransition?.(change)`,
        errors: [{ messageId: "transition" }],
      },
    ],
  })
})
