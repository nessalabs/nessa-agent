import assert from "node:assert/strict"
import test from "node:test"

import { personNameViolations } from "./person-names.mjs"

test("a window file may not show a principal id as a name, or pick its own fallback", () => {
  for (const text of [
    'name: person.you ? "You" : person.principalId,',
    "name: principalId,",
    'const shown = person.displayName ?? "Someone"',
  ])
    assert.equal(
      personNameViolations("src/desktop/shares/model/shares.ts", text).length,
      1,
      text,
    )
})

test("the owner, tests, code outside the window, and personName calls pass", () => {
  const text = 'name: person.principalId, shown: person.displayName ?? "x"'
  for (const path of [
    "src/desktop/teams/model/owner.ts",
    "src/desktop/teams/ui/teams-ui.test.tsx",
    "src/server/people.ts",
  ])
    assert.deepEqual(personNameViolations(path, text), [], path)
  assert.deepEqual(
    personNameViolations(
      "src/desktop/shares/adapters/shares-gateway.ts",
      "id: person.principalId,\n          name: personName(person),",
    ),
    [],
  )
})
