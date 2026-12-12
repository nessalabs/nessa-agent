import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { askFor, everything, projectOf, queryOf, QUERY_MAX } from "./library-ask"

const mine = qualifyEntityId("local", "ch_aaaaaaaaaa")
const onBoth = {
  id: mine,
  name: "desktop-app",
  places: {
    home: mine,
    on: { local: mine, box: qualifyEntityId("box", "ch_bbbbbbbbbb") },
  },
}
const onlyHere = { id: qualifyEntityId("local", "ch_cccccccccc"), name: "notes" }

describe("asking a computer for the Library", () => {
  it("[LIBRARY-020|test|filters-ask-the-gateway] sends the type, the reach and the typed words", () => {
    expect(askFor(everything, "local", [])).toEqual({ sort: "newest", limit: 60 })
    expect(
      askFor(
        { ...everything, type: "page", from: "shared", query: "  plan " },
        "local",
        [],
      ),
    ).toEqual({ sort: "newest", limit: 60, kind: "page", reach: "share", query: "plan" })
    expect(askFor({ ...everything, from: "mine" }, "local", [])?.reach).toBe("own")
  })

  it("[LIBRARY-021|test|project-asks-each-computer-it-is-on] names the project as that computer knows it", () => {
    const question = { ...everything, scope: { kind: "project" as const, project: mine } }
    expect(askFor(question, "local", [onBoth])?.channelId).toBe("ch_aaaaaaaaaa")
    expect(askFor(question, "box", [onBoth])?.channelId).toBe("ch_bbbbbbbbbb")
    expect(askFor(question, "elsewhere", [onBoth])).toBeNull()
    const single = {
      ...everything,
      scope: { kind: "project" as const, project: onlyHere.id },
    }
    expect(askFor(single, "box", [onlyHere])).toBeNull()
  })

  it("keeps at most the words the gateway takes", () => {
    expect([...queryOf("é".repeat(QUERY_MAX + 5))]).toHaveLength(QUERY_MAX)
  })

  it("finds a row's project on whichever computer it came from", () => {
    expect(
      projectOf({ gatewayId: "box", channelId: "ch_bbbbbbbbbb" }, [onBoth])?.name,
    ).toBe("desktop-app")
    expect(projectOf({ gatewayId: "box" }, [onBoth])).toBeUndefined()
  })
})
