const document = "desktop-workspace-browser-page-cover"

export const probes = [
  {
    document,
    name: "Hide the page before its picture is drawn",
    expectedRules: ["NeverBlank"],
    mutate: (spec) =>
      spec.replace(
        `painted' = TRUE\n  /\\ LET x == With("hiding", c)`,
        `painted' = FALSE\n  /\\ LET x == With("hiding", c)`,
      ),
  },
  {
    document,
    name: "Take the picture away before the page is shown again",
    expectedRules: ["NeverBlank"],
    mutate: (spec) =>
      spec.replace(
        `[] c.k \\in {"hiding", "covered"} -> [With("revealing", c) EXCEPT !.again = FALSE]`,
        `[] c.k \\in {"hiding", "covered"} -> Live(c.ask, 0, 0)`,
      ),
  },
  {
    document,
    name: "Keep painting a picture of a page that moved",
    expectedRules: ["PaintingIsCurrent"],
    mutate: (spec) =>
      spec.replace(`[] c.k \\in {"asking", "painting"} ->`, `[] c.k \\in {"asking"} ->`),
  },
  {
    document,
    name: "Take a picture that answers an older request",
    expectedRules: ["LatestPicture"],
    mutate: (spec) => spec.replace(`/\\ f.ask = c.ask /\\ f.g = c.g IN`, `/\\ f.g = c.g IN`),
  },
  {
    document,
    name: "Let the overlay show while the page is still being hidden",
    expectedRules: ["OverlaySeenOverHiddenPage"],
    mutate: (spec) =>
      spec.replace(`  \\/ x.k \\in {"painting", "hiding"}\n`, `  \\/ x.k \\in {"painting"}\n`),
  },
]
