import { describe, expect, it } from "vitest"
import { githubReferences } from "./github-refs"

describe("githubReferences", () => {
  it("links owner/repo#n anywhere and #n only in a project that takes its issues from GitHub", () => {
    expect(githubReferences("Fixed by nessalabs/nessa-ui#12 and #7.")).toEqual([
      { kind: "text", text: "Fixed by " },
      {
        kind: "reference",
        text: "nessalabs/nessa-ui#12",
        url: "https://github.com/nessalabs/nessa-ui/issues/12",
      },
      { kind: "text", text: " and #7." },
    ])
    expect(githubReferences("See #7.", "nessalabs/nessa-agent")).toEqual([
      { kind: "text", text: "See " },
      {
        kind: "reference",
        text: "#7",
        url: "https://github.com/nessalabs/nessa-agent/issues/7",
      },
      { kind: "text", text: "." },
    ])
  })

  it("leaves anchors, entities and words that only look like references alone", () => {
    for (const text of ["page#3", "&#39;", "a/b/c#4", "##5", "#x1"]) {
      expect(githubReferences(text, "o/r")).toEqual([{ kind: "text", text }])
    }
    expect(githubReferences("", "o/r")).toEqual([])
  })
})
