import { describe, expect, it } from "vitest"
import { artifactIn, type ArtifactChange } from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"
import { artifactChangeHub } from "./artifact-changes"

const conversationId = "6f0c3c1e-6a8f-4f4e-9b38-1c5f1b0a2d11"
const artifactId = "a".repeat(32)

describe("artifact changes", () => {
  it("tells each change to whoever follows its artifact on its gateway, whichever chat it came through", () => {
    const hub = artifactChangeHub()
    const remote = qualifyEntityId("gw-2", conversationId)
    const local: ArtifactChange[] = []
    const far: ArtifactChange[] = []
    hub.follow(artifactIn(conversationId, artifactId), (change) => local.push(change))
    const stop = hub.follow({ gatewayId: "gw-2", artifactId }, (change) =>
      far.push(change),
    )
    hub.take("gw-2", {
      conversationId,
      artifactId,
      kind: "version",
      version: 2,
      change: 3,
    })
    hub.take("local", { conversationId, artifactId, kind: "comments", change: 4 })
    stop()
    hub.take("gw-2", { conversationId, artifactId, kind: "unpublished", change: 5 })
    expect(far).toEqual([
      { kind: "version", key: artifactIn(remote, artifactId), version: 2, change: 3 },
    ])
    expect(local).toEqual([
      { kind: "comments", key: artifactIn(conversationId, artifactId), change: 4 },
    ])
  })
})
