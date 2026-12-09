import assert from "node:assert/strict"
import { X509Certificate } from "node:crypto"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { story, systemProcesses, waitFor } from "../../src/index.ts"
import { startPostgresDeployment } from "../postgres-deployment.ts"

const suffix = (deployment: string) => deployment.replaceAll("-", "_")

async function makeRootCa(name: string, abort: AbortSignal) {
  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-sandbox-root-"))
  try {
    const result = await systemProcesses().runUntil(
      {
        command: "openssl",
        args: [
          "req",
          "-x509",
          "-newkey",
          "ec",
          "-pkeyopt",
          "ec_paramgen_curve:prime256v1",
          "-nodes",
          "-keyout",
          "ca.key",
          "-out",
          "ca.pem",
          "-days",
          "365",
          "-subj",
          `/CN=${name}`,
          "-addext",
          "basicConstraints=critical,CA:TRUE,pathlen:0",
          "-addext",
          "keyUsage=critical,keyCertSign,cRLSign",
        ],
        cwd: directory,
        env: { PATH: process.env.PATH ?? "" },
        tag: "eval-sandbox-root-ca",
      },
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
    )
    if (result.status !== 0) {
      throw new Error(`openssl failed (${result.status}): ${result.stderr}`)
    }
    const cert = join(directory, "ca.pem")
    const key = join(directory, "ca.key")
    return {
      directory,
      cert,
      key,
      fingerprint: new X509Certificate(readFileSync(cert)).fingerprint256
        .replaceAll(":", "")
        .toLowerCase(),
      secret: readFileSync(key, "utf8").split("\n")[1]!,
    }
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    throw error
  }
}

export default story(
  {
    rule: "SBXLIFE-009",
    scenario: "sandbox-root-ca-import-and-audit",
    needs: ["world.postgres"],
  },
  async ({ abort }) => {
    const first = await makeRootCa("first sandbox root", abort)
    let second: Awaited<ReturnType<typeof makeRootCa>> | undefined
    try {
      second = await makeRootCa("second sandbox root", abort)
      const cell = await startPostgresDeployment({ abort })
      try {
        const provisioned = await cell.provision(abort)
        assert.equal(provisioned.status, 0, `provisioning failed: ${provisioned.text}`)

        const bring = (cert: string, key: string, ...more: string[]) =>
          cell.command(
            ["deployment", "import-sandbox-ca", "--cert", cert, "--key", key, ...more],
            abort,
          )

        const fresh = await bring(first.cert, first.key)
        assert.equal(fresh.status, 0, `first import failed: ${fresh.text}`)
        assert.ok(fresh.text.includes(first.fingerprint))
        assert.equal(
          fresh.text.includes(first.secret),
          false,
          "import command must not print private key",
        )

        const kept = await bring(second.cert, second.key, "--if-absent")
        assert.equal(kept.status, 0, `--if-absent failed: ${kept.text}`)
        assert.match(kept.text, /already stored/)
        assert.equal(kept.text.includes(second.fingerprint), false)

        const replica = await cell.start("a", abort)
        await cell.leader([replica], abort, 60_000)
        const live = await bring(second.cert, second.key)
        assert.notEqual(live.status, 0, "import refused while gateway leads")
        assert.match(live.text, /another replica leads/)
        await replica.stop()

        await waitFor(
          async () => {
            const held = await cell.sql(
              cell.postgres,
              `SELECT deadline >= clock_timestamp() FROM "d_${suffix(cell.deployment)}".deployment_lease`,
              abort,
            )
            return held !== "t"
          },
          (expired) => expired,
          AbortSignal.any([abort, AbortSignal.timeout(cell.ttlMs * 4 + 10_000)]),
          "deployment lease to expire after stop",
        )

        const crossed = await bring(first.cert, second.key)
        assert.notEqual(crossed.status, 0, "mismatched cert/key refused")
        assert.match(crossed.text, /nothing was changed/)

        const again = await bring(second.cert, second.key)
        assert.equal(again.status, 0, `second import failed: ${again.text}`)
        assert.ok(again.text.includes(second.fingerprint))
        assert.ok(again.text.includes(`replaces ${first.fingerprint}`))

        const auditedRaw = await cell.sql(
          cell.postgres,
          `SELECT json_build_object('initiator', initiator, 'fields', fields) FROM "a_${suffix(cell.deployment)}".audit_events WHERE kind='deployment.sandbox_ca_imported' ORDER BY sequence`,
          abort,
        )
        const audited = auditedRaw
          .split("\n")
          .filter(Boolean)
          .map(
            (row) =>
              JSON.parse(row) as {
                readonly initiator?: string
                readonly fields: {
                  readonly fingerprint: string
                  readonly replaced?: string | null
                }
              },
          )
        const shape = audited.map((each) => [
          each.fields.fingerprint,
          each.fields.replaced ?? null,
        ])
        assert.deepEqual(shape, [
          [first.fingerprint, null],
          [second.fingerprint, first.fingerprint],
        ])
        assert.equal(
          audited.every((each) => /^operator:.+/.test(each.initiator ?? "")),
          true,
          "every audit row names the operator",
        )

        const dump = await cell.dump(abort)
        for (const root of [first, second]) {
          assert.equal(dump.includes(root.secret), false)
          assert.equal(dump.includes(Buffer.from(root.secret).toString("hex")), false)
        }

        const last = await cell.start("b", abort)
        await cell.leader([last], abort, 60_000)
      } finally {
        await cell.close()
      }
    } finally {
      rmSync(first.directory, { recursive: true, force: true })
      if (second) rmSync(second.directory, { recursive: true, force: true })
    }
  },
)
