import { expect, it } from "vitest"
import { acceleratorChord } from "./summon-chord"

it("[PLUGCMD-006|unit|held-key-names-its-holder] reads the panel's shortcut as the keys it is", () => {
  expect(acceleratorChord("CmdOrCtrl+Shift+D", false)).toEqual({
    code: "KeyD",
    command: true,
    shift: true,
    alt: false,
    control: false,
  })
  expect(acceleratorChord("Cmd+Alt+7", true)).toMatchObject({ code: "Digit7", alt: true })
  expect(acceleratorChord("Alt+Space", true)).toBeUndefined()
  expect(acceleratorChord("Hyper+D", true)).toBeUndefined()
  expect(acceleratorChord("Super+Shift+D", false)).toBeUndefined()
})
