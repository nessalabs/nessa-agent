function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique host-bundle action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "tooling-host-bundle",
    name: "Verify checks the signature but not the archive's sha256",
    expectedRules: ["PublishedDescribesItsBytes"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Verify == signed > 0 /\\ signed = described /\\ described = archive /\\ checked' = TRUE",
        "Verify == signed > 0 /\\ signed = described /\\ checked' = TRUE",
      ),
  },
  {
    document: "tooling-host-bundle",
    name: "Rebuilding the archive keeps an earlier check",
    expectedRules: ["PublishedDescribesItsBytes"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Pack == archive < MaxBuild /\\ archive' = archive + 1 /\\ checked' = FALSE /\\ UNCHANGED <<described, signed, published, accepted>>",
        "Pack == archive < MaxBuild /\\ archive' = archive + 1 /\\ UNCHANGED <<checked, described, signed, published, accepted>>",
      ),
  },
  {
    document: "tooling-host-bundle",
    name: "Publish without checking",
    expectedRules: ["PublishedDescribesItsBytes"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Publish == checked /\\ published = None",
        "Publish == published = None",
      ),
  },
]
