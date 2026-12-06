import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { boardGateway, sharedBoard, sharedBoardOf } from "./board-key"

describe("board keys", () => {
  it("names another owner's board on a gateway and reads it back", () => {
    for (const owner of [
      { kind: "person", id: "p1" },
      { kind: "group", id: "team:a@b" },
    ] as const)
      for (const gatewayId of ["local", "gw-2"]) {
        const key = sharedBoard(owner, gatewayId)
        expect(sharedBoardOf(key)).toEqual({ owner, gatewayId })
        for (const project of ["chan_1", "a#b@c:d"])
          expect(sharedBoardOf(sharedBoard(owner, gatewayId, project))).toEqual({
            owner,
            gatewayId,
            project,
          })
      }
  })

  it("reads a project's own board as no other owner", () => {
    expect(sharedBoardOf("default")).toBeUndefined()
    expect(sharedBoardOf("gw:remote:c1")).toBeUndefined()
    expect(sharedBoardOf("shared:robot:x@local")).toBeUndefined()
  })

  it("names the gateway a shared board is on, and a qualified board's own", () => {
    const owner = { kind: "person", id: "p" } as const
    expect(boardGateway(sharedBoard(owner, "guest:k.1", "c"))).toBe("guest:k.1")
    expect(boardGateway(sharedBoard(owner, "local"))).toBe("local")
    expect(boardGateway(qualifyEntityId("box", "c"))).toBe("box")
    expect(boardGateway("c")).toBe("local")
  })
})
