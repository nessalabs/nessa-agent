import assert from "node:assert/strict"
import test from "node:test"
import {
  parseRustHostCommands,
  parseTsHostCommands,
  rawTauriInvokeViolations,
  tauriIpcParityFailures,
} from "./tauri-ipc.mjs"

const SAMPLE_LIB_RS = `
let commands = match role {
    app_link::Role::Nessa => Box::new(tauri::generate_handler![
        platform::set_frosted,
        #[cfg(target_os = "macos")]
        startup::copy_nessa_to_applications,
        desktop_window::desktop_zoom,
    ]),
    app_link::Role::Panel => Box::new(tauri::generate_handler![
        platform::set_frosted,
        roles::available_update,
    ]),
};
`

const SAMPLE_CONTRACT = `
export interface HostCommands {
  set_frosted: { args: { frosted: boolean }; result: void; role: "both" }
  copy_nessa_to_applications: { args: { expectedRevision: number }; result: null; role: "nessa" }
  desktop_zoom: { args: { zoom: number }; result: void; role: "nessa" }
  available_update: { args: undefined; result: null; role: "panel" }
  "plugin:window|start_dragging": { args: undefined; result: void; role: "both" }
}
`

test("parseRustHostCommands resolves nessa, panel, and both roles including cfg-gated commands", () => {
  const { commands, error } = parseRustHostCommands(SAMPLE_LIB_RS)
  assert.equal(error, null)
  assert.deepEqual(Object.fromEntries(commands), {
    set_frosted: "both",
    copy_nessa_to_applications: "nessa",
    desktop_zoom: "nessa",
    available_update: "panel",
  })
})

test("parseTsHostCommands extracts bare and quoted plugin commands with roles", () => {
  const { commands, error } = parseTsHostCommands(SAMPLE_CONTRACT)
  assert.equal(error, null)
  assert.deepEqual(Object.fromEntries(commands), {
    set_frosted: "both",
    copy_nessa_to_applications: "nessa",
    desktop_zoom: "nessa",
    available_update: "panel",
    "plugin:window|start_dragging": "both",
  })
})

test("tauriIpcParityFailures passes when Rust and TS contracts match 1:1", () => {
  assert.deepEqual(tauriIpcParityFailures(SAMPLE_LIB_RS, SAMPLE_CONTRACT), [])
})

test("tauriIpcParityFailures catches missing TS command, extra TS command, and role mismatch", () => {
  const badContract = `
export interface HostCommands {
  set_frosted: { args: { frosted: boolean }; result: void; role: "nessa" }
  copy_nessa_to_applications: { args: { expectedRevision: number }; result: null; role: "nessa" }
  available_update: { args: undefined; result: null; role: "panel" }
  ghost_command: { args: undefined; result: void; role: "nessa" }
}
`
  const failures = tauriIpcParityFailures(SAMPLE_LIB_RS, badContract)
  assert.equal(failures.length, 3)
  assert.ok(
    failures.some((line) => line.includes("desktop_zoom") && line.includes("missing")),
  )
  assert.ok(
    failures.some((line) => line.includes("set_frosted") && line.includes('"both"')),
  )
  assert.ok(
    failures.some(
      (line) => line.includes("ghost_command") && line.includes("not registered"),
    ),
  )
})

test("rawTauriInvokeViolations forbids raw invoke() outside src/host/ipc.ts and startup-actions.js", () => {
  assert.deepEqual(
    rawTauriInvokeViolations("src/host/ipc.ts", `return invoke<void>("restart_nessa")`),
    [],
  )
  assert.deepEqual(
    rawTauriInvokeViolations(
      "src/host/startup-actions.js",
      `void internals.invoke("restart_nessa")`,
    ),
    [],
  )
  assert.deepEqual(
    rawTauriInvokeViolations("src/host/window.test.ts", `invoke("restart_nessa")`),
    [],
  )
  assert.deepEqual(
    rawTauriInvokeViolations("src/host/window.ts", `return invokeHost("restart_nessa")`),
    [],
  )
  assert.equal(
    rawTauriInvokeViolations("src/host/window.ts", `return invoke("restart_nessa")`)
      .length,
    1,
  )
  assert.equal(
    rawTauriInvokeViolations("src/desktop/feature.ts", `await invoke<string>("foo")`)
      .length,
    1,
  )
})
