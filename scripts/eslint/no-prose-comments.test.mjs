import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"

import { noProseComments } from "./no-prose-comments.mjs"

new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    ecmaVersion: "latest",
    sourceType: "module",
  },
}).run("no-prose-comments", noProseComments, {
  valid: [
    'const url = "https://example.test/path"',
    "const line = /https?:\\/\\//u",
    "const input = `/* this text belongs to the template */`",
    { filename: "view.tsx", code: "const node = <p>https://example.test</p>" },
    "// @vitest-environment jsdom\nconst x = 1",
    "// @ts-expect-error: negative compile test\nconst x: string = 1",
    "/* prettier-ignore */\nconst x = [1,   2]",
    "/* @__PURE__ */ make()",
    "// eslint-disable-next-line no-console\nconsole.log(1)",
    "void import(/* @vite-ignore */ name)",
    "/** @license MIT */\nconst x = 1",
    "#!/usr/bin/env node\nconsole.log(1)",
  ],
  invalid: [
    {
      code: "// Explain the next line.\nconst x = 1",
      errors: [{ messageId: "prose", line: 1 }],
    },
    { code: "const x = 1 /* explanation */", errors: [{ messageId: "prose", line: 1 }] },
    {
      code: "/** Explain the type. */\ntype X = number",
      errors: [{ messageId: "prose", line: 1 }],
    },
    {
      code: "// @todo remove later\nconst x = 1",
      errors: [{ messageId: "prose", line: 1 }],
    },
    {
      filename: "view.tsx",
      code: "const node = <p>{/* prose */}hello</p>",
      errors: [{ messageId: "prose", line: 1 }],
    },
  ],
})
