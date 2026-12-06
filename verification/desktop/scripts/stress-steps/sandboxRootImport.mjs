import { execFileSync } from "node:child_process"
import { X509Certificate } from "node:crypto"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"

export const pair = { needs: [] }

async function until(check, ms) {
  const end = Date.now() + ms
  do {
    if (await check()) return true
    await sleep(200)
  } while (Date.now() < end)
  return false
}

const leading = (replica) => async () =>
  replica.running() && replica.leads() && (await replica.healthy())

const suffix = (deployment) => deployment.replaceAll("-", "_")

function imports(postgres, deployment) {
  const rows = execFileSync(
    "psql",
    [
      postgres,
      "-v",
      "ON_ERROR_STOP=1",
      "-qAt",
      "-c",
      `SELECT json_build_object('initiator', initiator, 'fields', fields) FROM "a_${suffix(deployment)}".audit_events WHERE kind='deployment.sandbox_ca_imported' ORDER BY sequence`,
    ],
    { stdio: "pipe", encoding: "utf8" },
  )
  return rows
    .split("\n")
    .filter(Boolean)
    .map((row) => JSON.parse(row))
}

function stored(postgres, deployment) {
  return execFileSync(
    "pg_dump",
    ["--no-owner", "-n", `*_${suffix(deployment)}`, postgres],
    {
      stdio: "pipe",
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
    },
  )
}

function root(name) {
  const directory = mkdtempSync(join(tmpdir(), "nessa-sandbox-root-"))
  execFileSync(
    "openssl",
    [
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
    { cwd: directory, stdio: "pipe" },
  )
  const cert = join(directory, "ca.pem")
  const key = join(directory, "ca.key")
  return {
    directory,
    cert,
    key,
    fingerprint: new X509Certificate(readFileSync(cert)).fingerprint256
      .replaceAll(":", "")
      .toLowerCase(),
    secret: readFileSync(key, "utf8").split("\n")[1],
  }
}

export default async function sandboxRootImportStep(pair, step, failures) {
  const fail = (text) => failures.push(`sandboxRootImport: ${text}`)
  const cell = pair.sibling()
  const roots = [root("first sandbox root"), root("second sandbox root")]
  const [first, second] = roots
  const bring = (cert, key, ...more) =>
    cell.command("deployment", "import-sandbox-ca", "--cert", cert, "--key", key, ...more)
  try {
    const provisioned = cell.provision()
    if (provisioned.status !== 0) return fail(`provisioning failed: ${provisioned.text}`)

    const fresh = bring(first.cert, first.key)
    if (fresh.status !== 0 || !fresh.text.includes(first.fingerprint))
      return fail(`the first import failed or named another root: ${fresh.text}`)
    if (fresh.text.includes(first.secret))
      fail("the command printed the root's private key")

    const kept = bring(second.cert, second.key, "--if-absent")
    if (
      kept.status !== 0 ||
      !/already stored/.test(kept.text) ||
      kept.text.includes(second.fingerprint)
    )
      fail(`an import asked only if none is stored did not keep the root: ${kept.text}`)

    const replica = await cell.start()
    if (!(await until(leading(replica), 60_000)))
      return fail(`the deployment never started:\n${replica.describe()}`)
    const live = bring(second.cert, second.key)
    if (live.status === 0 || !/another replica leads/.test(live.text))
      fail(`an import was not refused while a gateway leads: ${live.text}`)
    await replica.stop()
    await sleep(pair.ttlMs)

    const crossed = bring(first.cert, second.key)
    if (crossed.status === 0 || !/nothing was changed/.test(crossed.text))
      fail(`a certificate with another root's key was not refused: ${crossed.text}`)

    const again = bring(second.cert, second.key)
    if (
      again.status !== 0 ||
      !again.text.includes(second.fingerprint) ||
      !again.text.includes(`replaces ${first.fingerprint}`)
    )
      return fail(
        `the second import failed, or did not say it replaces the first root: ${again.text}`,
      )

    const audited = imports(cell.postgres, cell.deployment)
    const shape = audited.map((each) => [
      each.fields.fingerprint,
      each.fields.replaced ?? null,
    ])
    const expected = [
      [first.fingerprint, null],
      [second.fingerprint, first.fingerprint],
    ]
    if (JSON.stringify(shape) !== JSON.stringify(expected))
      fail(
        `the audit holds ${JSON.stringify(shape)}, not one record for each import that happened`,
      )
    if (!audited.every((each) => /^operator:.+/.test(each.initiator ?? "")))
      fail(`an import's audit record does not name the operator who ran it`)

    const dump = stored(cell.postgres, cell.deployment)
    for (const each of roots)
      if (
        dump.includes(each.secret) ||
        dump.includes(Buffer.from(each.secret).toString("hex"))
      )
        fail("the deployment's database holds a root's private key in the clear")

    const last = await cell.start()
    if (!(await until(leading(last), 60_000)))
      return fail(`the deployment did not start after the import:\n${last.describe()}`)
    step.evidence = { deployment: cell.deployment, audited: shape }
  } catch (error) {
    fail(error.message)
  } finally {
    await cell.close()
    for (const each of roots) rmSync(each.directory, { recursive: true, force: true })
  }
}
