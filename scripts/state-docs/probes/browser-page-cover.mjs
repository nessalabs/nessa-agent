const document = "desktop-workspace-browser-page-cover"

export const probes = [
  {
    document,
    name: "Hide the page on any decode report, drawn or not",
    expectedRules: ["NeverBlank"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ LET drawn == painted \\/ (d.m = mount /\\ Slot(c) # 0) IN`,
        `  /\\ LET drawn == painted IN`,
      ),
  },
  {
    document,
    name: "Reuse a picture taken ahead under its old request number",
    expectedRules: ["NeverBlank"],
    mutate: (spec) =>
      spec.replace(
        `[With("painting", c) EXCEPT !.ask = c.ask + 1, !.pic = c.ask + 1]`,
        `With("painting", c)`,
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
    mutate: (spec) =>
      spec.replace(`/\\ f.ask = c.ask /\\ f.g = c.g IN`, `/\\ f.g = c.g IN`),
  },
  {
    document,
    name: "Let the overlay show while the page is still being hidden",
    expectedRules: ["OverlaySeenOverHiddenPage"],
    mutate: (spec) =>
      spec.replace(
        `  \\/ x.k \\in {"painting", "hiding"}\n`,
        `  \\/ x.k \\in {"painting"}\n`,
      ),
  },
]
