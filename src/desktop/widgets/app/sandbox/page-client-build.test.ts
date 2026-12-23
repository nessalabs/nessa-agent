import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, it } from "vitest"
import { pageClient, pageClientModule } from "./page-client"

it("[CALL-009|test|page-has-no-node] does not build a page client that needs Node", async () => {
  const folder = mkdtempSync(join(tmpdir(), "nessa-page-client-"))
  try {
    const build = (source: string) => {
      const entry = join(folder, "entry.ts")
      writeFileSync(entry, source)
      const load = pageClient(entry).load as unknown as (
        this: { addWatchFile(file: string): void },
        id: string,
      ) => Promise<string>
      return load.call({ addWatchFile: () => {} }, `\0${pageClientModule}`)
    }
    await expect(build("console.log(1)")).resolves.toContain("console.log(1)")
    await expect(
      build('import * as fs from "node:fs/promises"\nconsole.log(fs)'),
    ).rejects.toThrow("must not need Node")
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
})
