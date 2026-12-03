import { mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fakeHosts, hostBundle, nessaHost } from "../../../host-service/fake-hosts.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "remoteHosts",
  default: 1,
  what: "times `nessa host` adds a machine reached with ssh (a fake ssh running the real nessa under the host's own HOME) to the running gateway, updates it to a bundle that cannot start and sees it roll back with the gateway id kept, updates it to a good one, and removes it with --uninstall --purge, while the window lists the registration from remote.list and never its credential, before the conversation goes on",
  after: 310,
}

/**
 * remoteHost: the laptop gateway the stress run talks to registers a host
 * that `nessa host add` installed over ssh
 * (docs/state/services/host/remote/remote-operation.md). The window sees the
 * registration (remote.list), never the credential; a broken update rolls
 * back on the host and leaves the registration as it was; a good update
 * keeps the gateway id; remove --uninstall --purge forgets it on both sides.
 */
export default async function remoteHostStep(run, step, failures) {
  const stack = run.stack.gateway
  const scratch = mkdtempSync(join(tmpdir(), "nessa-stress-remote-"))
  const fakes = fakeHosts(scratch, { box: null })
  const home = join(scratch, "laptop")
  mkdirSync(home, { recursive: true, mode: 0o700 })
  const environment = {
    ...stack.environment,
    ...fakes.laptop,
    HOME: home,
    PATH: `${fakes.bin}:${process.env.PATH}`,
  }
  const host = (...args) =>
    nessaHost(stack.executable, environment, ...args, "--credential-file", stack.token)
  const listed = async () =>
    (await run.client.wire.request("remote.list", {})).items.filter(
      (item) => item.sshAlias === "box",
    )
  try {
    const added = host(
      "add",
      "box",
      "--bundle",
      hostBundle(scratch, stack.executable, "0.0.1"),
    )
    if (!added.receipt?.ok) {
      failures.push(`nessa host add box: ${JSON.stringify(added)}`)
      return
    }
    const gatewayId = added.receipt.gatewayId
    const rows = await listed()
    if (rows.length !== 1 || rows[0].gatewayId !== gatewayId)
      failures.push(`remote.list after add: ${JSON.stringify(rows)}`)
    if (JSON.stringify(rows).includes("credential"))
      failures.push("remote.list shows a credential")

    const broken = host(
      "update",
      "box",
      "--bundle",
      hostBundle(scratch, stack.executable, "0.0.2", { broken: true }),
    )
    if (broken.receipt?.refusal !== "health_failed_rolled_back")
      failures.push(`a broken update did not roll back: ${JSON.stringify(broken)}`)
    const serving = fakes.status("box")
    if (!serving?.serving || serving.current !== added.receipt.installed)
      failures.push(`after the rollback the host serves ${JSON.stringify(serving)}`)
    const kept = await listed()
    if (kept.length !== 1 || kept[0].buildVersion !== rows[0]?.buildVersion)
      failures.push(`the rollback changed the registration: ${JSON.stringify(kept)}`)

    const updated = host(
      "update",
      "box",
      "--bundle",
      hostBundle(scratch, stack.executable, "0.0.3"),
    )
    if (!updated.receipt?.ok || updated.receipt.gatewayId !== gatewayId)
      failures.push(`update to 0.0.3: ${JSON.stringify(updated)}`)
    if (fakes.status("box")?.current !== updated.receipt?.installed)
      failures.push("the host does not run 0.0.3 after the update")

    const removed = host("remove", "box", "--uninstall", "--purge")
    if (!removed.receipt?.ok)
      failures.push(`remove --uninstall --purge: ${JSON.stringify(removed)}`)
    if ((await listed()).length !== 0)
      failures.push("box is still registered after remove")
  } finally {
    fakes.stop()
    rmSync(scratch, { recursive: true, force: true })
  }
  await replyStep(run, step, failures)
}
