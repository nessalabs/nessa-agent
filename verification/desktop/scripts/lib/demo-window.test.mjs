import { strict as assert } from "node:assert"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { windowEnvironment, windowSettings, windowSettingsPath } from "./demo-window.mjs"

const gateway = {
  directory: "/tmp/demo/data",
  environment: { NESSA_STAGE: "ci", NESSA_PORT: "50421", NESSA_INSTANCE: "demo" },
}

test("the app's settings name the demo gateway's folder, instance and port", () => {
  assert.deepEqual(windowSettings(gateway), {
    onboarding: { completed: true },
    service: { dataRoot: "/tmp/demo/data", instance: "demo", port: 50421 },
  })
})

test("the settings go where the app at that stage reads them", () => {
  assert.equal(
    windowSettingsPath("/h", "ci", "darwin"),
    "/h/Library/Application Support/so.nessa.app/ci/settings.json",
  )
  assert.equal(
    windowSettingsPath("/h", "ci", "linux"),
    "/h/.config/so.nessa.app/ci/settings.json",
  )
  const conf = JSON.parse(
    readFileSync(
      join(fileURLToPath(import.meta.url), "../../../../../src-tauri/tauri.conf.json"),
      "utf8",
    ),
  )
  assert.equal(conf.identifier, "so.nessa.app")
})

test("the app runs at the gateway's stage and port, in a home of its own", () => {
  const environment = windowEnvironment(gateway, "/tmp/demo/window-home", {
    HOME: "/Users/person",
    CARGO_HOME: "/Users/person/.cargo",
    PATH: "/bin",
  })
  assert.equal(environment.HOME, "/tmp/demo/window-home")
  assert.equal(environment.XDG_CONFIG_HOME, "/tmp/demo/window-home/.config")
  assert.equal(environment.CARGO_HOME, "/Users/person/.cargo")
  assert.ok(environment.RUSTUP_HOME.endsWith(".rustup"))
  assert.equal(environment.NESSA_STAGE, "ci")
  assert.equal(environment.VITE_NESSA_STAGE, "ci")
  assert.equal(environment.NESSA_PORT, "50421")
  assert.equal(environment.PATH, "/bin")
})
