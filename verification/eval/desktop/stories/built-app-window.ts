import assert from "node:assert/strict"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { builtApp, NESSA, VAULT_SETUP, WORK_HERE } from "../native-app/built-app.ts"

const PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
const DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"

export default story(
  {
    rule: "BUILTAPP-001",
    scenario: "built-window-completes-a-turn-and-leaves-nothing",
    needs: ["world.local", "world.window.native", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, agents, abort }) => {
    const client = await people.owner.app()
    const app = await builtApp(world, abort)
    let kept: readonly string[]
    try {
      const refused = systemProcesses().run(
        app.binary(NESSA),
        ["login_shell"],
        app.env,
        world.id,
      )
      assert.equal(refused.status, 2, refused.stderr)
      assert.match(refused.stderr, /unexpected argument "login_shell"/)

      const window = await app.drive(NESSA)
      await window.until<number>(
        `return document.querySelectorAll("[data-workspace]").length`,
        (count) => count === 1,
        "the built app to mount its desktop workspace",
      )
      await window.click(`${VAULT_SETUP} button`, "Later")
      await window.click(WORK_HERE)
      await agents.claude.queueTurn({
        steps: [
          { do: "text", chunks: ["built app saw ${prompt.images}"] },
          { do: "end" },
        ],
      })
      await window.type(`${DOCK} [data-composer-field]`, "built app hello")
      await window.read(
        `const [selector, png] = arguments;
         const bytes = Uint8Array.from(atob(png), (char) => char.charCodeAt(0));
         const data = new DataTransfer();
         data.items.add(new File([bytes], "built-app.png", { type: "image/png" }));
         document.querySelector(selector).dispatchEvent(
           new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));`,
        `${DOCK} [data-composer-field]`,
        PNG,
      )
      await window.until<number>(
        `return document.querySelectorAll(arguments[0]).length`,
        (count) => count === 1,
        "the image to appear in the composer",
        `${DOCK} .desktop-composer-images img`,
      )
      await window.click(`${DOCK} button`, "Send")
      await window.until<string>(
        `return document.querySelector(".workspace-transcript")?.textContent ?? ""`,
        (text) => text.includes("built app saw image/png"),
        "the agent's reply to show in the built app",
      )
      const [chat] = (await client.sessions.list()).items
      const sent = await waitFor(
        () => client.sessions.get({ sessionId: chat.sessionId }),
        (view) => view.messages.at(-1)?.status === "completed",
        abort,
        "the built app's turn to complete",
      )
      assert.deepEqual(
        sent.messages
          .at(-1)
          ?.attachments?.map(({ mediaType: mimeType, size }) => [mimeType, size]),
        [["image/png", Buffer.from(PNG, "base64").length]],
      )
    } catch (error) {
      throw new Error(`${String(error)}\n${app.output().slice(-4_000)}`, { cause: error })
    } finally {
      kept = await app.stop()
      client.close()
    }
    assert.deepEqual(kept, [], "the built app left a process behind")
  },
)
