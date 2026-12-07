import { spawn } from "node:child_process"
import { once } from "node:events"
import { connect } from "node:net"
import { createInterface } from "node:readline"
import { exited } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { chatLink } from "./chat-link.mjs"
import { closeAfterFailure } from "./cli.mjs"
import { grantChats } from "./grant-chat.mjs"

async function startRelay(binary) {
  const relay = spawn(binary, ["relay", "serve", "--listen", "127.0.0.1:0"], {
    stdio: ["ignore", "ignore", "pipe"],
  })
  const lines = createInterface({ input: relay.stderr })
  const stop = async () => {
    relay.kill("SIGTERM")
    if (!(await exited(relay, 3000))) {
      relay.kill("SIGKILL")
      if (!(await exited(relay, 3000))) throw new Error("Opaque relay did not stop")
    }
  }
  const abort = AbortSignal.timeout(5000)
  const ready = new Promise((resolve, reject) => {
    relay.once("error", reject)
    relay.once("exit", () => reject(new Error("Opaque relay exited during startup")))
    abort.addEventListener("abort", () =>
      reject(new Error("Opaque relay did not listen")),
    )
    lines.on("line", (line) => {
      const match = /^Relay listening on 127\.0\.0\.1:(\d+)$/.exec(line)
      if (match) resolve(Number(match[1]))
    })
  })
  try {
    return { port: await ready, close: stop }
  } catch (error) {
    return closeAfterFailure(error, stop)
  }
}

async function assertDirectRefused(address) {
  const target = new URL("http://" + address)
  const socket = connect({ host: target.hostname, port: Number(target.port) })
  try {
    await once(socket, "connect", { signal: AbortSignal.timeout(1000) })
  } catch (error) {
    if (error.code === "ECONNREFUSED") return
    throw new Error("The follower's saved direct endpoint did not refuse TCP", {
      cause: error,
    })
  } finally {
    socket.destroy()
  }
  throw new Error("The follower's direct endpoint still accepts TCP")
}

/** Shape only the enrolled follower's active path. The relay registration leg stays local. */
export async function startChatRecordRoute({ transport, binary, nativePort, network }) {
  if (!["direct", "relay"].includes(transport)) {
    throw new Error("Unknown retained transport " + transport)
  }
  const relay = transport === "relay" ? await startRelay(binary) : null
  return {
    native: {
      enabled: true,
      listenAddress: "127.0.0.1:" + nativePort,
      ...(relay ? { relay: "127.0.0.1:" + relay.port } : {}),
    },
    close: async () => relay?.close(),
    async openFollower({ follower, grantor, ids }) {
      const link = await chatLink(relay?.port ?? nativePort, network)
      let enrollment
      try {
        if (relay) enrollment = await chatLink(nativePort, { rttMs: 0, megabits: 1000 })
        const address = enrollment?.address ?? link.address
        const relayAddress = relay ? link.address : undefined
        const enrolled = {}
        const credentialId = await grantChats(
          follower,
          { client: grantor, address, relay: relayAddress },
          ids,
          enrolled,
          {
            waitMs: relay ? 95_000 : undefined,
            afterEnrollment: relay
              ? async () => {
                  await enrollment.close()
                  enrollment = undefined
                  await assertDirectRefused(address)
                }
              : undefined,
          },
        )
        const check = async () => {
          const { items } = await follower.peer.list()
          const peer = items.find((item) =>
            Buffer.from(item.peerKey).equals(Buffer.from(enrolled.peerKey)),
          )
          if (
            peer?.phase !== "active" ||
            peer.address !== address ||
            peer.relay !== relayAddress
          )
            throw new Error("The enrolled follower's saved route changed")
          if (relay) await assertDirectRefused(address)
          const bytes = link.bytes()
          if (!link.count() || !bytes.toOrigin || !bytes.fromOrigin)
            throw new Error(
              "The enrolled follower did not exchange bytes on the shaped link",
            )
          return {
            transport,
            directRefused: Boolean(relay),
            shapedConnections: link.count(),
            shapedBytes: bytes,
          }
        }
        await check()
        return {
          peerKey: enrolled.peerKey,
          credentialId,
          link,
          check,
          close: () => link.close(),
        }
      } catch (error) {
        return closeAfterFailure(error, async () => {
          try {
            await enrollment?.close()
          } finally {
            await link.close()
          }
        })
      }
    },
  }
}
