import { join } from "node:path"
import test from "node:test"
import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"

import { clientEntrance } from "./client-entrance.mjs"

const tester = new RuleTester({
  languageOptions: { parser: tseslint.parser, sourceType: "module" },
})
const at = (path, code) => ({ filename: join(process.cwd(), path), code })
const refused = (path, code, messageId) => ({
  ...at(path, code),
  errors: [{ messageId }],
})

const forms = (name) => [
  `import { a } from "${name}"`,
  `import type { A } from "${name}"`,
  `export { a } from "${name}"`,
  `export * from "${name}"`,
  `const a = import("${name}")`,
  `let a: import("${name}").A`,
  `import a = require("${name}")`,
  "import(`" + name + "`)",
  ...["mock", "unmock", "doMock", "doUnmock", "importActual", "importMock"].map(
    (load) => `vi.${load}("${name}")`,
  ),
  `require("${name}")`,
]
const APPS = ["src/desktop/a.ts", "verification/eval/src/a.ts"]
const OTHERS = [
  "packages/nessa-client/examples/a.ts",
  "packages/nessa-client/src/a.ts",
  "scripts/a.ts",
]
const TESTS = [
  "src/desktop/a.test.ts",
  "src/desktop/a.test.tsx",
  "src/desktop/testing/a.ts",
  "src/desktop/testing.ts",
]

test("[CALL-010|test|each-side-keeps-its-entrance] our apps use the internal entrance, nobody else does, and the stand-in is for tests", () => {
  tester.run("client-entrance", clientEntrance, {
    valid: [
      ...APPS.flatMap((path) => forms("@nessa/client/internal").map((f) => at(path, f))),
      ...APPS.map((path) => at(path, `import { a } from "@nessa/client/node"`)),
      ...APPS.map((path) => at(path, "import(`@nessa/client${rest}`)")),
      ...OTHERS.flatMap((path) => forms("@nessa/client").map((f) => at(path, f))),
      ...TESTS.flatMap((path) => forms("@nessa/client/testing").map((f) => at(path, f))),
    ],
    invalid: [
      ...APPS.flatMap((path) =>
        forms("@nessa/client").map((f) => refused(path, f, "apps")),
      ),
      ...OTHERS.flatMap((path) =>
        forms("@nessa/client/internal").map((f) => refused(path, f, "others")),
      ),
      ...[...APPS, ...OTHERS].flatMap((path) =>
        forms("@nessa/client/testing").map((f) => refused(path, f, "tests")),
      ),
    ],
  })
})
