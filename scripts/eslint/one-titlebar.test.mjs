import test from "node:test"
import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"
import { oneTitlebar } from "./one-titlebar.mjs"

RuleTester.it = test
RuleTester.describe = (_name, run) => run()

const tester = new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    parserOptions: { ecmaFeatures: { jsx: true } },
  },
})

const errors = [{ messageId: "marked" }]

tester.run("one-titlebar", oneTitlebar, {
  valid: ['const bar = <header data-drag-pane="1" />', "bar.dataset.dragPane = key"],
  invalid: [
    { code: "const bar = <header data-tauri-drag-region />", errors },
    { code: 'const bar = { "data-tauri-drag-region": true }', errors },
    {
      code: 'const bar = <header {...{ [`data-tauri-drag-region`]: "deep" }} />',
      errors,
    },
    { code: 'bar.dataset.tauriDragRegion = ""', errors },
  ],
})
