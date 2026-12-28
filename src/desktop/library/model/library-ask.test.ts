import { artifactBounds } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import type { Channel } from "../../workspace/model/workspace-index"
import {
  anyApp,
  appChoiceName,
  appOfChoice,
  appOffers,
  askFor,
  everything,
  LIBRARY_PAGE,
  projectOf,
  queryOf,
  typeChoices,
  typeOffers,
} from "./library-ask"

const QUERY_MAX = artifactBounds.libraryQueryCharacters

const mine = qualifyEntityId("local", "ch_aaaaaaaaaa")
const project = (fields: Pick<Channel, "id" | "name"> & Partial<Channel>): Channel =>
  ({ sectionId: "projects", private: false, topic: "", ...fields }) as Channel

const onBoth = project({
  id: mine,
  name: "desktop-app",
  places: {
    home: mine,
    on: { local: mine, box: qualifyEntityId("box", "ch_bbbbbbbbbb") },
  },
})
const onlyHere = project({ id: qualifyEntityId("local", "ch_cccccccccc"), name: "notes" })

describe("asking a computer for the Library", () => {
  it("[LIBRARY-020|test|filters-ask-the-gateway] sends the type, the reach and the typed words", () => {
    expect(askFor(everything, "local", [], QUERY_MAX)).toEqual({
      sort: "newest",
      limit: 60,
    })
    expect(
      askFor(
        { ...everything, type: "page", from: "shared", query: "  plan " },
        "local",
        [],
        QUERY_MAX,
      ),
    ).toEqual({ sort: "newest", limit: 60, kind: "page", reach: "share", query: "plan" })
    expect(askFor({ ...everything, sort: "recent" }, "local", [], QUERY_MAX)?.sort).toBe(
      "recent",
    )
    expect(askFor({ ...everything, from: "mine" }, "local", [], QUERY_MAX)?.reach).toBe(
      "own",
    )
  })

  it("[LIBRARY-021|test|project-asks-each-computer-it-is-on] names the project as that computer knows it", () => {
    const question = { ...everything, scope: { kind: "project" as const, project: mine } }
    expect(askFor(question, "local", [onBoth], QUERY_MAX)?.channelId).toBe(
      "ch_aaaaaaaaaa",
    )
    expect(askFor(question, "box", [onBoth], QUERY_MAX)?.channelId).toBe("ch_bbbbbbbbbb")
    expect(askFor(question, "elsewhere", [onBoth], QUERY_MAX)).toBeNull()
    const single = {
      ...everything,
      scope: { kind: "project" as const, project: onlyHere.id },
    }
    expect(askFor(single, "box", [onlyHere], QUERY_MAX)).toBeNull()
  })

  it("keeps at most the words the gateway takes", () => {
    expect([...queryOf("é".repeat(QUERY_MAX + 5), QUERY_MAX)]).toHaveLength(QUERY_MAX)
  })

  it("finds a row's project on whichever computer it came from", () => {
    expect(
      projectOf({ gatewayId: "box", channelId: "ch_bbbbbbbbbb" }, [onBoth])?.name,
    ).toBe("desktop-app")
    expect(projectOf({ gatewayId: "box" }, [onBoth])).toBeUndefined()
  })
})

describe("library bounds", () => {
  it("[LIBRARY-020] stays within the schema's page bound", () => {
    expect(LIBRARY_PAGE).toBeLessThanOrEqual(artifactBounds.libraryPage)
  })
})

describe("the Type menu's choices", () => {
  it("[LIBRARY-026|test|the-menu-offers-only-kinds-that-exist] offers Any type and the kinds that exist, keeps the chosen one, and offers all when none are known", () => {
    expect(typeOffers(["document", "image"], "any")).toEqual(["any", "document", "image"])
    expect(typeOffers(["image"], "code")).toEqual(["any", "image", "code"])
    expect(typeOffers([], "any")).toEqual(["any"])
    expect(typeOffers(null, "any")).toEqual(typeChoices)
  })
})

describe("the App menu's choices", () => {
  it("[PLUGIN-010|test|library-app-menu-offers-apps-that-exist] offers Any app and the apps that saved something, by name, keeps the chosen one, and falls back to the rows' apps when none are known", () => {
    expect(appOffers([], [], null)).toEqual([])
    expect(appOffers(["student-workspace", "notes"], [], null)).toEqual([
      anyApp,
      "notes",
      "student-workspace",
    ])
    expect(appOffers([], [], "notes")).toEqual([anyApp, "notes"])
    expect(appOffers(null, [{ app: "notes" }, {}, { app: "notes" }], null)).toEqual([
      anyApp,
      "notes",
    ])
    expect(appOffers(null, [], null)).toEqual([])
    expect(appChoiceName(anyApp)).toBe("Any app")
    expect(appChoiceName("student-workspace")).toBe("Student workspace")
    expect(appOfChoice(anyApp)).toBeNull()
    expect(appOfChoice("notes")).toBe("notes")
  })

  it("[PLUGIN-010|test|library-filters-by-app] asks the gateway for the chosen app's artifacts only", () => {
    expect(
      askFor({ ...everything, app: "student-workspace" }, "local", [], QUERY_MAX),
    ).toEqual({ sort: "newest", limit: 60, app: "student-workspace" })
    expect(askFor(everything, "local", [], QUERY_MAX)?.app).toBeUndefined()
  })
})
