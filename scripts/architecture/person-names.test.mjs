import assert from "node:assert/strict"
import test from "node:test"

import { personNameViolations } from "./person-names.mjs"

test("a window file may not show a principal id as a name, or pick its own fallback", () => {
  for (const [path, text] of [
    [
      "src/desktop/shares/model/shares.ts",
      'name: person.you ? "You" : person.principalId,',
    ],
    ["src/desktop/shares/model/shares.ts", "name: principalId,"],
    [
      "src/desktop/shares/model/shares.ts",
      'const shown = person.displayName ?? "Someone"',
    ],
    ["src/conversation/ui/transcript-note.tsx", "<bdi>\n  {person}\n</bdi>"],
    [
      "src/conversation/ui/transcript-note.tsx",
      "<RandomAvatar seed={person} name={person} />",
    ],
    [
      "src/conversation/ui/transcript-note.tsx",
      'const shown = note.author.personName ?? "x"',
    ],
  ])
    assert.equal(personNameViolations(path, text).length, 1, text)
})

test("the owner, tests, code outside the window, and personName calls pass", () => {
  const text = 'name: person.principalId, shown: person.displayName ?? "x"'
  for (const path of [
    "src/conversation/model/person-name.ts",
    "src/desktop/teams/ui/teams-ui.test.tsx",
    "src/server/people.ts",
  ])
    assert.deepEqual(personNameViolations(path, text), [], path)
  for (const [path, ok] of [
    [
      "src/desktop/shares/adapters/shares-gateway.ts",
      "id: person.principalId,\n          name: personName(person),",
    ],
    [
      "src/conversation/ui/transcript-note.tsx",
      "<RandomAvatar seed={person} name={personName({ displayName: note.author.personName })} />",
    ],
  ])
    assert.deepEqual(personNameViolations(path, ok), [], ok)
})
