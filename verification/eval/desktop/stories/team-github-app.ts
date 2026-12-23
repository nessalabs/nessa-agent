import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "TEAMGHAPP-001",
    scenario: "github-app-read-and-connector-create-require-registration",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const client = await people.owner.client()
    const readResult = await client.calls.organization.getGithubApp()
    assert.equal(readResult.registered, false)

    const { organizationId } = await client.calls.connection.get()
    const { revision } = await client.calls.organization.listConnectors()
    await assert.rejects(
      () =>
        client.calls.organization.createConnector({
          revision,
          ownerId: organizationId,
          kind: "github_app",
          name: "eval-unregistered-gh-app",
          installationId: 999_999,
        }),
      (error: unknown) => {
        const code =
          typeof error === "object" && error !== null && "code" in error
            ? String((error as { code?: unknown }).code)
            : ""
        return (
          code === "github_app_not_registered" ||
          code === "connector_owner_not_found" ||
          code === "invalid_request"
        )
      },
      "creating a github_app connector before registering an App must be refused",
    )
  },
)
