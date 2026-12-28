import assert from "node:assert/strict"
import { chmod, link, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { story } from "../../src/index.ts"
import { loadClient } from "../../src/person.ts"

export default story(
  {
    rule: "WINPRIV-001",
    scenario: "local-credential-source-loopback-and-private-file-acl",
    needs: [],
  },
  async () => {
    await loadClient()
    const { LocalFileCredentialSource } = await import("@nessa/client/node")
    const root = await mkdtemp(join(tmpdir(), "nessa-eval-private-"))
    const file = join(root, "token")
    try {
      if (process.platform === "win32") {
        const {
          NessaPrivateFileUnavailableError,
          NessaPrivateFileUnsafeError,
          windowsPrivateFile,
        } =
          await import("../../../../packages/nessa-client/src/transport/windows-private-file.ts")
        await windowsPrivateFile("reserve", file)
        await windowsPrivateFile("write", file, "fixture-only\n")
        assert.equal(await windowsPrivateFile("read", file), "fixture-only\n")
        await assert.rejects(
          windowsPrivateFile("reserve", file),
          NessaPrivateFileUnavailableError,
        )
        const alias = join(root, "alias")
        await link(file, alias)
        await assert.rejects(
          windowsPrivateFile("read", file),
          NessaPrivateFileUnsafeError,
        )
        await rm(alias)
        const inherited = join(root, "inherited")
        await writeFile(inherited, "fixture")
        await assert.rejects(
          windowsPrivateFile("read", inherited),
          NessaPrivateFileUnsafeError,
        )
      } else {
        await writeFile(file, "fixture-only\n", { mode: 0o600 })
        await chmod(file, 0o600)
      }

      const source = new LocalFileCredentialSource({
        dataDir: root,
        file,
        ...(process.platform === "win32" ? {} : { uid: process.getuid?.() }),
      })
      assert.equal(
        await source.load({
          clientId: "chat",
          stage: "ci",
          url: "ws://127.0.0.1:7420/session",
        }),
        "fixture-only",
      )
      await assert.rejects(() =>
        source.load({
          clientId: "chat",
          stage: "ci",
          url: "wss://example.com/session",
        }),
      )
    } finally {
      await rm(root, { recursive: true, force: true })
    }
  },
)
