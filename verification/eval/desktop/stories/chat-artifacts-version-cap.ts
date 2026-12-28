import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  artifactsNamed,
  openChat,
  revise,
  runTurn,
  openArtifactWithoutLiveText,
} from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { everyVersion } from "../../src/client-steps.ts"

const MAX_VERSIONS: number = JSON.parse(
  readFileSync(join(repoRoot, "protocol/product/areas/shared/schema.json"), "utf8"),
).$defs.ArtifactVersion.maximum

const NAME = `${"log-".repeat(60)}.md`
const TITLE = "Log ".repeat(60).trim()

export default story(
  {
    rule: "ARTIFACT-007",
    scenario: "version-cap",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifacts.listVersions",
      "artifact.window",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the log",
      [writeFile(`outputs/${NAME}`, `# ${TITLE}\n\n1\n`), publish(`outputs/${NAME}`)],
      "published",
      abort,
    )
    const [log] = await artifactsNamed(owner, chat, NAME)
    assert.ok(log)
    for (let version = 1; version < MAX_VERSIONS; version += 1) {
      await revise(owner, chat, log.artifactId, version, `# ${TITLE}\n\n${version + 1}\n`)
    }
    assert.equal(
      await refusal(
        revise(owner, chat, log.artifactId, MAX_VERSIONS, `# ${TITLE}\n\nmore\n`),
      ),
      "version_limit_reached",
    )
    const { versions } = await everyVersion(owner, {
      sessionId: chat,
      artifactId: log.artifactId,
    })
    assert.deepEqual(
      versions.map(({ version }) => version),
      Array.from({ length: MAX_VERSIONS }, (_, index) => index + 1),
      "every version is read once, in order",
    )
    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactWithoutLiveText(page, chat, NAME, abort)
    const artifact = page.locator("[data-artifact-view]")
    await artifact.locator('[data-artifact-action="edit"]').click()
    await artifact
      .locator('[data-slate-editor][contenteditable="true"]')
      .getByText("200")
      .click()
    await page.keyboard.press("End")
    await page.keyboard.type(" more")
    await artifact.locator('[data-artifact-action="edit"]').click()
    await waitFor(
      () => artifact.locator('[data-artifact-refusal="version_cap"]').count(),
      (count) => count === 1,
      abort,
      "the window to say the artifact holds all the versions it can",
    )
    assert.deepEqual(window.errors(), [])
  },
)
