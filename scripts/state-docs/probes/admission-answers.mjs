const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

export const probes = [
  {
    document: "gateway-admission-answers",
    name: "Answer a store outage unauthorized, as before #2295",
    expectedRules: ["NoFalseSignOut"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "\nMomentaryAnswersWait == TRUE",
        "\nMomentaryAnswersWait == FALSE",
      ),
  },
  {
    document: "gateway-admission-answers",
    name: "Let a second classifier count only Unavailable as passing",
    expectedRules: ["SurfacesAgree"],
    mutate: (spec) =>
      replaceOnce(spec, "\nOneClassifier == TRUE", "\nOneClassifier == FALSE"),
  },
]
