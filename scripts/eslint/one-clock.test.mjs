/**
 * These run under `pnpm lint:rules`, beside the other rule tests, for the same
 * reason: a rule tester needs ESLint itself.
 */
import test from "node:test"
import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"

import { oneClock } from "./one-clock.mjs"

const tester = new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    ecmaVersion: "latest",
    sourceType: "module",
  },
})

const run = (cases) => tester.run("one-clock", oneClock, cases)

test("a direct read of the platform clock is refused", () => {
  run({
    valid: [],
    invalid: [
      { code: `const at = Date.now()`, errors: [{ messageId: "direct" }] },
      { code: `const at = new Date()`, errors: [{ messageId: "direct" }] },
      { code: `const at = performance.now()`, errors: [{ messageId: "direct" }] },
      // Reached through a window or a frame is the same clock.
      { code: `const at = view.performance.now()`, errors: [{ messageId: "direct" }] },
      { code: `const at = window.Date.now()`, errors: [{ messageId: "direct" }] },
      { code: `const at = new globalThis.Date()`, errors: [{ messageId: "direct" }] },
      // Handed on uncalled, it is still the real clock.
      { code: `const [at] = useState(Date.now)`, errors: [{ messageId: "direct" }] },
      {
        code: `const clock = { now: performance.now }`,
        errors: [{ messageId: "direct" }],
      },
      // Called without \`new\`, Date reads the time and returns it as a string.
      { code: `const at = Date()`, errors: [{ messageId: "direct" }] },
    ],
  })
})

test("a clock handed in, and dates made from a value, are allowed", () => {
  run({
    valid: [
      `const at = clock.now()`,
      `const at = now()`,
      `const at = new Date(record.createdAt)`,
      `const at = new Date(0)`,
      `const text = Date.parse(value)`,
      `const late = Date.UTC(2026, 0, 1)`,
    ],
    invalid: [],
  })
})
