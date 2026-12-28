function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique cloud-box-install action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "gateway-cloud-box-install"

export const probes = [
  {
    document,
    name: "Hand the sha256 without checking the signature",
    expectedRules: ["OnlyCheckedShaHanded"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Hand == Open /\\ checked /\\ sha = "none" /\\ sha\' = manifest',
        'Hand == Open /\\ manifest /= "none" /\\ sha = "none" /\\ sha\' = manifest',
      ),
  },
  {
    document,
    name: "Unpack without comparing the bytes to the sha256",
    expectedRules: ["InstalledOnlyGenuine"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Unpack == Open /\\ download /= "none" /\\ download = sha /\\ tree',
        'Unpack == Open /\\ download /= "none" /\\ tree',
      ),
  },
  {
    document,
    name: "Start from a tree still being unpacked",
    expectedRules: ["RunsOnlyCompleteGenuine"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Start == Open /\\ tree = "genuine"',
        'Start == Open /\\ tree \\in {"partial", "genuine"}',
      ),
  },
  {
    document,
    name: "Drop a box from the list when its install fails",
    expectedRules: ["MadeIsListed"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Fail == Open /\\ outcome\' = "failed"\n  /\\ UNCHANGED <<manifest, checked, sha, download, tree, running, vm, listed>>',
        "Fail == Open /\\ outcome' = \"failed\" /\\ listed' = FALSE\n  /\\ UNCHANGED <<manifest, checked, sha, download, tree, running, vm>>",
      ),
  },
]
