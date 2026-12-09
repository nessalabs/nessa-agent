import assert from "node:assert/strict"
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, test } from "node:test"
import {
  CELL_TENANCY_RECORD,
  cellHostOf,
  cellOriginOf,
  cellRecords,
  cells,
  parseTenancyRows,
} from "./cells.ts"

describe("world.cells helpers and harness", () => {
  test("parseTenancyRows parses and sorts tenancy output matching cell.rs format", () => {
    const output = [
      "beta organization=org_beta state=suspended placement-epoch=2 revision=4",
      "alpha organization=org_alpha state=serving placement-epoch=1 revision=3",
      "unrelated header line",
    ].join("\n")
    assert.deepEqual(parseTenancyRows(output), [
      {
        deployment: "alpha",
        organization: "org_alpha",
        state: "serving",
        placementEpoch: 1,
        revision: 3,
      },
      {
        deployment: "beta",
        organization: "org_beta",
        state: "suspended",
        placementEpoch: 2,
        revision: 4,
      },
    ])
    assert.equal(cellHostOf("alpha"), "alpha.cell.test")
    assert.equal(cellOriginOf("alpha"), "https://alpha.cell.test")
  })

  test("cellRecords reads cell.tenancy via runUntil and throws on non-zero exit", async () => {
    const ok = cellRecords("http://127.0.0.1:1", "/bin/nessa", {}, async () => ({
      status: 0,
      stdout: "alpha organization=org_alpha state=serving placement-epoch=1 revision=2\n",
      stderr: "",
    }))
    assert.deepEqual(ok.records, ["gateway.health", CELL_TENANCY_RECORD])
    const rows = await ok.rows(CELL_TENANCY_RECORD)
    assert.equal(rows.length, 1)
    assert.deepEqual(rows[0].key, ["alpha"])

    const bad = cellRecords("http://127.0.0.1:1", "/bin/nessa", {}, async () => ({
      status: 1,
      stdout: "",
      stderr: "db locked",
    }))
    await assert.rejects(bad.rows(CELL_TENANCY_RECORD), /cell tenancy list failed/)
  })

  test("prepare rejects empty or invalid deployment names and cleans directory on provisioning failure", async () => {
    const root = mkdtempSync(join(tmpdir(), "eval-cells-test-"))
    const fakeBinary = join(root, "nessa")
    writeFileSync(fakeBinary, "")
    const context = {
      worldId: "w-cell",
      controlDir: join(root, "control"),
      build: "stress" as const,
      run: () => ({ status: 1, stdout: "", stderr: "init boom" }),
      runUntil: async () => ({ status: 1, stdout: "", stderr: "init boom" }),
    }
    try {
      await assert.rejects(
        cells({ executable: fakeBinary, deployments: [] }).prepare(context),
        /at least one deployment/,
      )
      await assert.rejects(
        cells({ executable: fakeBinary, deployments: ["Bad_Name"] }).prepare(context),
        /invalid cell deployment name/,
      )
      await assert.rejects(
        cells({ executable: fakeBinary, deployments: ["alpha"] }).prepare(context),
        /provisioning cell deployment alpha failed: init boom/,
      )
      assert.equal(existsSync(join(root, "cell")), false)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  test("prepare writes deployment env files (including NESSA_EVAL_CONTROL on eval builds), sets acknowledges false, and disposes cleanly", async () => {
    const { readFileSync } = await import("node:fs")
    const root = mkdtempSync(join(tmpdir(), "eval-cells-ok-"))
    const fakeBinary = join(root, "nessa")
    writeFileSync(fakeBinary, "")
    try {
      const prepared = await cells({
        executable: fakeBinary,
        deployments: ["alpha", "beta"],
      }).prepare({
        worldId: "w-cell-ok",
        controlDir: join(root, "control"),
        build: "eval",
        run: (_cmd, args, env) => {
          const tokenIdx = args.indexOf("--owner-token-file")
          if (tokenIdx >= 0) writeFileSync(args[tokenIdx + 1], "owner-tok")
          const surfaceDir = join(
            env.NESSA_DATA_DIR,
            env.NESSA_STAGE,
            "instances",
            env.NESSA_INSTANCE,
            "auth",
            "surfaces",
          )
          mkdirSync(surfaceDir, { recursive: true })
          writeFileSync(join(surfaceDir, "nessa-panel.token"), "app-tok")
          return { status: 0, stdout: "", stderr: "" }
        },
        runUntil: async () => ({ status: 0, stdout: "", stderr: "" }),
      })
      assert.equal(prepared.processes.length, 1)
      assert.deepEqual(prepared.processes[0].args, ["cell", "serve"])
      assert.equal(prepared.processes[0].acknowledges, false)
      assert.equal(typeof prepared.processes[0].leaves, "function")
      const alphaEnv = readFileSync(
        join(root, "cell", "deployments", "alpha.env"),
        "utf8",
      )
      assert.match(alphaEnv, /NESSA_EVAL_CONTROL=/)
      assert.equal(existsSync(join(root, "cell", "deployments", "beta.env")), true)
      await prepared.dispose()
      assert.equal(existsSync(join(root, "cell")), false)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })
})
