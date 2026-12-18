const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (flag, from, to) => (spec) =>
  replaceOnce(spec, `\n${flag} == ${from}`, `\n${flag} == ${to}`)

export const probes = [
  {
    document: "gateway-provider-cutover",
    name: "A transfer gives the item a new handle",
    expectedRules: ["IdsKeptAcrossMoves"],
    mutate: flip("KeepHandle", "TRUE", "FALSE"),
  },
  {
    document: "gateway-provider-cutover",
    name: "A put adopts any pending issue of its repository, whatever the number",
    expectedRules: ["AdoptOnlyOwn"],
    mutate: flip("AdoptAnywhere", "FALSE", "TRUE"),
  },
  {
    document: "gateway-provider-cutover",
    name: "A scan closes the pending adoptions of every repository",
    expectedRules: ["ClosedOnlyOnEvidence"],
    mutate: flip("CloseEarly", "FALSE", "TRUE"),
  },
  {
    document: "gateway-provider-cutover",
    name: "Losing access to a repository leaves its pending adoptions showing",
    expectedRules: ["RevokedShowsNothing"],
    mutate: flip("ReleasePending", "TRUE", "FALSE"),
  },
]
