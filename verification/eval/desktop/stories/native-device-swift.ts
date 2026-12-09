import assert from "node:assert/strict"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, story, systemProcesses } from "../../src/index.ts"

const PRODUCTION_SWIFT = [
  "NativeProductWorker.swift",
  "NativeSessionWorker.swift",
  "NativeWorkerError.swift",
  "ProductSubmitLane.swift",
] as const

const TEST_HARNESSES = [
  "check-joined-record.swift",
  "check-paired.swift",
  "check-product-request.swift",
  "check-saved.swift",
  "check-simulator.swift",
  "check-submit-lane.swift",
  "check-worker.swift",
] as const

export default story(
  {
    rule: "NATDEV-001",
    scenario: "native-device-swift-harnesses-and-bindings-contract",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world }) => {
    const swiftDir = join(repoRoot, "crates/nessa-device-client/swift")
    const testsDir = join(repoRoot, "crates/nessa-device-client/tests/swift")

    for (const file of PRODUCTION_SWIFT) {
      const fullPath = join(swiftDir, file)
      assert.equal(existsSync(fullPath), true, `missing production Swift source: ${file}`)
      assert.ok(readFileSync(fullPath, "utf8").trim().length > 0)
    }

    for (const file of TEST_HARNESSES) {
      const fullPath = join(testsDir, file)
      assert.equal(existsSync(fullPath), true, `missing Swift test harness: ${file}`)
      assert.ok(readFileSync(fullPath, "utf8").includes("@main"))
    }

    const pairedRust = readFileSync(
      join(
        repoRoot,
        "crates/nessa-server/tests/composition/read_only_online/native_session.rs",
      ),
      "utf8",
    )
    assert.ok(pairedRust.includes("NESSA_NATIVE_SWIFT_CHECK"))
    assert.ok(pairedRust.includes("generated_swift_runs_paired_native_lifecycle"))

    const joinedRust = readFileSync(
      join(
        repoRoot,
        "crates/nessa-server/tests/composition/read_only_online/relay_reading/record_head/joined_swift.rs",
      ),
      "utf8",
    )
    assert.ok(joinedRust.includes("NESSA_NATIVE_JOINED_SWIFT_CHECK"))
    assert.ok(
      joinedRust.includes("generated_swift_worker_commits_two_joined_record_pages"),
    )

    const buildScript = readFileSync(
      join(repoRoot, "scripts/build-native-device.sh"),
      "utf8",
    )
    assert.ok(buildScript.includes("crates/nessa-device-client/swift/*.swift"))

    if (process.platform === "darwin") {
      const processes = systemProcesses()
      const env: Record<string, string> = {}
      for (const [key, value] of Object.entries(process.env)) {
        if (value !== undefined) env[key] = value
      }
      const tag = `eval-native-swift-${world.id}`
      const hasSwift = processes.run("sh", ["-c", "command -v swiftc"], env, tag)
      if (hasSwift.status === 0) {
        const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-swift-"))
        try {
          const strictFlags = [
            "-swift-version",
            "6",
            "-strict-concurrency=complete",
            "-warnings-as-errors",
            "-parse-as-library",
          ]
          const submitBin = join(scratch, "check-submit-lane")
          const submitBuild = processes.run(
            "swiftc",
            [
              ...strictFlags,
              join(swiftDir, "NativeWorkerError.swift"),
              join(swiftDir, "ProductSubmitLane.swift"),
              join(testsDir, "check-submit-lane.swift"),
              "-o",
              submitBin,
            ],
            env,
            tag,
          )
          assert.equal(
            submitBuild.status,
            0,
            `compile check-submit-lane: ${submitBuild.stderr}`,
          )
          const submitRun = processes.run(submitBin, [], env, tag)
          assert.equal(submitRun.status, 0, `run check-submit-lane: ${submitRun.stderr}`)

          const productBin = join(scratch, "check-product-request")
          const productBuild = processes.run(
            "swiftc",
            [
              ...strictFlags,
              join(swiftDir, "NativeWorkerError.swift"),
              join(swiftDir, "ProductSubmitLane.swift"),
              join(swiftDir, "NativeProductWorker.swift"),
              join(testsDir, "check-product-request.swift"),
              "-o",
              productBin,
            ],
            env,
            tag,
          )
          assert.equal(
            productBuild.status,
            0,
            `compile check-product-request: ${productBuild.stderr}`,
          )
          const productRun = processes.run(productBin, [], env, tag)
          assert.equal(
            productRun.status,
            0,
            `run check-product-request: ${productRun.stderr}`,
          )
        } finally {
          rmSync(scratch, { recursive: true, force: true })
        }
      }
    }
  },
)
