import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { afterEach, expect, it, vi } from "vitest"
import type { NessaClientConnectOptions } from "../application/options.js"
import { NessaCredentialUnavailableError } from "../ports/credential-source.js"
import { NessaClient } from "./nessa-client.js"
import { NessaClient as NodeClient } from "./node.js"

const options: NessaClientConnectOptions = {
  role: "surface",
  surface: { kind: "cli", instance: "test" },
  client: { id: "test", version: "1", platform: "node" },
}

afterEach(() => {
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
})

it("reads no local credential unless the Node entrance is used", async () => {
  const home = await mkdtemp(join(tmpdir(), "nessa-entrances-"))
  try {
    const folder = join(home, "dev", "auth", "surfaces")
    await mkdir(folder, { recursive: true, mode: 0o700 })
    await writeFile(join(folder, "test.token"), "secret", { mode: 0o600 })
    vi.stubEnv("NESSA_DATA_DIR", home)
    vi.stubEnv("NESSA_INSTANCE", undefined)
    const opened = vi.fn((_url: string) => {
      throw new Error("opened")
    })
    vi.stubGlobal("WebSocket", opened)
    await expect(NessaClient.connect(options)).rejects.toBeInstanceOf(
      NessaCredentialUnavailableError,
    )
    expect(opened).not.toHaveBeenCalled()
    await expect(NodeClient.connect(options)).rejects.toThrow("opened")
    expect(opened).toHaveBeenCalledWith("ws://127.0.0.1:7421/session")
  } finally {
    await rm(home, { recursive: true, force: true })
  }
})
