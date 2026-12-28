import assert from "node:assert/strict"
import test from "node:test"
import { windowCustomEventViolations } from "./window-custom-events.mjs"

test("flags untyped and generic CustomEvent construction in non-test src files", () => {
  assert.equal(
    windowCustomEventViolations(
      "src/desktop/settings/ui/settings-view.tsx",
      "window.dispatchEvent(new CustomEvent('nessa:close-settings'))",
    ).length,
    1,
  )
  assert.equal(
    windowCustomEventViolations(
      "src/desktop/settings/ui/settings-view.tsx",
      "window.dispatchEvent(new CustomEvent<SettingsOpening>('nessa:open-settings', { detail }))",
    ).length,
    1,
  )
})

test("allowlists titlebar iframe bubbling CustomEvent and ignores test files and comments", () => {
  assert.deepEqual(
    windowCustomEventViolations(
      "src/desktop/adapters/titlebar.ts",
      "element.dispatchEvent(new CustomEvent<FramePress>('nessa:frame-titlebar', { bubbles: true }))",
    ),
    [],
  )
  assert.deepEqual(
    windowCustomEventViolations(
      "src/desktop/settings/ui/settings-view.test.tsx",
      "window.dispatchEvent(new CustomEvent('nessa:close-settings'))",
    ),
    [],
  )
  assert.deepEqual(
    windowCustomEventViolations(
      "src/desktop/settings/ui/settings-view.tsx",
      "// new CustomEvent('ignored')",
    ),
    [],
  )
})
