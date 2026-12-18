import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { story } from "../../src/index.ts"
import { systemProcesses } from "../../src/process.ts"

const ROOT = resolve(import.meta.dirname, "../../../..")
const HARNESS = resolve(ROOT, "verification/eval/desktop/fixtures/page-load-regression")

export default story(
  {
    rule: "PAGELOAD-001",
    scenario: "startup-face-assets-and-refusal-catalogue-integrity",
    needs: [],
  },
  async ({ abort }) => {
    const temporary = mkdtempSync(join(tmpdir(), "nessa-page-load-"))
    const processes = systemProcesses()
    try {
      const write = (relPath: string, content: string) => {
        const target = join(temporary, relPath)
        mkdirSync(dirname(target), { recursive: true })
        writeFileSync(target, content)
      }

      const diagnostic = readFileSync(join(ROOT, "src-tauri/src/page_load.rs"), "utf8")
      write(
        "src-tauri/src/page_load.rs",
        diagnostic +
          readFileSync(join(HARNESS, "probe.rs"), "utf8").replace(
            "/* WINDOW_ARGUMENT */",
            diagnostic.includes("windows: &[&str]")
              ? ', &["main", "setup", "desktop"]'
              : "",
          ),
      )

      const hasState = diagnostic.includes("mod state;")
      if (hasState) {
        write(
          "src-tauri/src/page_load/state.rs",
          readFileSync(join(ROOT, "src-tauri/src/page_load/state.rs"), "utf8"),
        )
        write(
          "src-tauri/src/state_main.rs",
          readFileSync(join(HARNESS, "state_main.rs"), "utf8"),
        )
      }

      for (const file of [
        "startup-face.html",
        "startup-screen.css",
        "startup-actions.js",
        "startup-refusals.json",
      ]) {
        write(`src/host/${file}`, readFileSync(join(ROOT, `src/host/${file}`), "utf8"))
      }
      write("src-tauri/src/main.rs", readFileSync(join(HARNESS, "host.rs"), "utf8"))

      const lock = readFileSync(join(ROOT, "Cargo.lock"), "utf8")
      write("Cargo.lock", lock)
      const dependencies = ["url", "http", "tracing", "serde_json"]
        .map((name) => {
          const version = lock.match(
            new RegExp(`name = "${name}"\\nversion = "([^"]+)"`),
          )?.[1]
          assert.ok(version, `Missing ${name} in Cargo.lock`)
          return `${name} = "=${version}"`
        })
        .concat(
          `nessa-timer = { path = ${JSON.stringify(join(ROOT, "crates/nessa-timer"))} }`,
        )
        .join("\n")

      const stateHarness = hasState
        ? '\n[[test]]\nname = "page_load_state"\npath = "src-tauri/src/state_main.rs"\nharness = false\n'
        : ""
      write(
        "Cargo.toml",
        `[package]\nname = "page-load-synthetic-regression"\nversion = "0.0.0"\nedition = "2021"\n[lib]\npath = "src-tauri/src/main.rs"\n[workspace]\n[dependencies]\n${dependencies}\n[lints.rust]\nunused_imports = "deny"\nunexpected_cfgs = { level = "allow", check-cfg = ['cfg(dev)'] }\n${stateHarness}`,
      )

      const env: Record<string, string> = {}
      for (const [key, value] of Object.entries(process.env)) {
        if (typeof value === "string") env[key] = value
      }
      const result = await processes.runUntil(
        {
          command: "cargo",
          args: ["test", "--manifest-path", join(temporary, "Cargo.toml")],
          env,
          cwd: ROOT,
          tag: "pageload-001",
        },
        abort,
      )
      assert.equal(
        result.status,
        0,
        `page_load synthetic cargo test failed:\n${result.stdout}\n${result.stderr}`,
      )
    } finally {
      rmSync(temporary, { recursive: true, force: true })
    }
  },
)
