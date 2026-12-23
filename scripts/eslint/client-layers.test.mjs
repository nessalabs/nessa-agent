import assert from "node:assert/strict"
import { existsSync } from "node:fs"
import test from "node:test"
import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"

import { NOT_YET, clientLayers } from "./client-layers.mjs"

const tester = new RuleTester({
  languageOptions: { parser: tseslint.parser, sourceType: "module" },
})

const source = "packages/nessa-client/src"
const at = (path, code, extra) => ({
  filename: `/repo/${source}/${path}`,
  code,
  options: [{ notYet: {} }],
  ...extra,
})
const refused = (path, code, messageId = "crosses") =>
  at(path, code, { errors: [{ messageId }] })

const run = (cases) => tester.run("client-layers", clientLayers, cases)

test("[BORDER-007] a folder imports inward, and an entrance imports anything", () => {
  run({
    valid: [
      at("application/calls.ts", `import { a } from "../ports/wire.js"`),
      at("application/calls.ts", `import { a } from "./errors.js"`),
      at("presentation/groups/a.ts", `import { a } from "../../application"`),
      at("transport/socket.ts", `import type { Wire } from "../ports/wire.js"`),
      at("transport/socket.ts", `import { open } from "node:fs/promises"`),
      at("presentation/groups/sessions.ts", `export { a } from "../../domain/id.js"`),
      at("entrances/node.ts", `import { Socket } from "../transport/socket.js"`),
      at(
        "domain/ports.ts",
        `import json from "../../../../protocol/defaults/ports.json"`,
      ),
      at("transport/all.ts", `import.meta.glob("./*.ts")`),
      at("index.ts", `export * from "./transport/index.js"`),
      { filename: "/repo/src/domain/a.ts", code: `import "../transport/b.js"` },
    ],
    invalid: [
      refused("domain/id.ts", `import { a } from "../ports/wire.js"`),
      refused("ports/wire.ts", `import { a } from "../application/calls.js"`),
      refused("application/calls.ts", `import { a } from "../transport/socket.js"`),
      refused("transport/socket.ts", `import { a } from "../application/calls.js"`),
      refused("presentation/sessions.ts", `import { a } from "../entrances/node.js"`),
      refused("presentation/sessions.ts", `import { a } from "../index.js"`),
      refused("presentation/sessions.ts", `import { a } from ".."`),
      refused("presentation/sessions.ts", `import { a } from "@nessa/client"`),
      refused("application/calls.ts", `import { a } from "../transport"`),
      refused("application/calls.ts", `import "../../src/transport/socket.js"`),
      refused(
        "application/calls.ts",
        `import "../../../nessa-client/src/transport/a.js"`,
      ),
      refused(
        "application/calls.ts",
        `import.meta.glob("../transport/*.ts")`,
        "computed",
      ),
    ],
  })
})

test("[BORDER-007] every way of importing counts, types too", () => {
  const wrong = "../transport/socket.js"
  run({
    valid: [],
    invalid: [
      `import "${wrong}"`,
      `import type { A } from "${wrong}"`,
      `export { a } from "${wrong}"`,
      `export * from "${wrong}"`,
      `void import("${wrong}")`,
      `type A = import("${wrong}").A`,
      `void import(\`${wrong}\`)`,
      `import t = require("${wrong}")`,
    ].map((code) => refused("application/calls.ts", code)),
  })
})

test("[BORDER-007] only a transport or an entrance imports what a page does not have", () => {
  const computed = `const fs = "node:fs"\nvoid import(fs)`
  run({
    valid: [
      at("entrances/node.ts", `import { join } from "node:path"`),
      at("transport/file.ts", `import { join } from "node:path"`),
      at("transport/file.ts", computed),
    ],
    invalid: [
      refused("application/calls.ts", `import { join } from "node:path"`, "node"),
      refused("application/calls.ts", `import { join } from "path"`, "node"),
      refused("application/calls.ts", computed, "computed"),
    ],
  })
})

test("[BORDER-007] a new folder needs a place first", () => {
  run({
    valid: [],
    invalid: ["helpers/a.ts", "constructor/a.ts", "loose.ts"].map((path) =>
      refused(path, `export const a = 1`, "unplaced"),
    ),
  })
})

test("[BORDER-007] a listed import passes until it is gone, then must leave the list", () => {
  const options = [{ notYet: { "application/calls.ts": ["transport"] } }]
  run({
    valid: [
      at("application/calls.ts", `import { a } from "../transport/a.js"`, { options }),
    ],
    invalid: [
      { ...refused("application/calls.ts", `export const a = 1`, "gone"), options },
      {
        ...refused(
          "application/calls.ts",
          `import { a } from "../transport/a.js"\nimport { b } from "../entrances/b.js"`,
        ),
        options,
      },
    ],
  })
})

test("[BORDER-007] every file on the list exists", () => {
  for (const path of Object.keys(NOT_YET))
    assert.ok(existsSync(`${source}/${path}`), `${path} is gone; take it off NOT_YET`)
})
