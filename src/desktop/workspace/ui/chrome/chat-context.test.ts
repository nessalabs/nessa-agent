import { describe, expect, it } from "vitest"
import { folderName, publishedKeys, tokens } from "./chat-context"

describe("Chat context's words", () => {
  it("names a folder by the last part of its path", () => {
    expect(folderName("/Users/me/Documents/NessaLabs/nessa-agent")).toBe("nessa-agent")
    expect(folderName("C:\\\\code\\\\nessa-agent\\\\")).toBe("nessa-agent")
    expect(folderName("/")).toBe("/")
  })

  it("says a token count as people do", () => {
    expect(tokens(950)).toBe("950")
    expect(tokens(200_000)).toBe("200K")
    expect(tokens(1_000_000)).toBe("1M")
    expect(tokens(1_500_000)).toBe("1.5M")
  })

  it("lists each name once, its newest record, under a key no window of records moves", () => {
    const plan = { name: "plan.md", digest: "sha256:a" }
    const again = { name: "plan.md", digest: "sha256:c" }
    const shot = { name: "shot.png", digest: "sha256:b" }
    const keyed = publishedKeys([again, plan, shot])
    expect(keyed.map(({ key }) => key)).toEqual(["plan.md", "shot.png"])
    expect(keyed[0]?.file).toBe(again)
    const versions = Array.from({ length: 65 }, (_, n) => ({
      name: "report.md",
      digest: `sha256:${n}`,
    }))
    expect(publishedKeys(versions.slice(0, 64))).toEqual([
      { file: versions[0], key: "report.md" },
    ])
    expect(publishedKeys(versions.slice(1))).toEqual([
      { file: versions[1], key: "report.md" },
    ])
  })

  it("keeps a file's key when it is published again under the same name", () => {
    const plan = { name: "plan.md", digest: "sha256:a" }
    const again = { name: "plan.md", digest: "sha256:c" }
    const shot = { name: "shot.png", digest: "sha256:b" }
    expect(publishedKeys([again, shot]).map(({ key }) => key)).toEqual(
      publishedKeys([plan, shot]).map(({ key }) => key),
    )
  })
})
