const sheet = "desktop-workspace-issues-github-sheet"
const gateway = "gateway-issue-linked-work"

export const probes = [
  {
    document: gateway,
    name: "Start a second fetch while one runs",
    expectedRules: ["SingleFlight"],
    mutate: (spec) =>
      spec.replace(
        "/\\ connected /\\ flights = {} /\\ ~limited",
        "/\\ connected /\\ ~limited",
      ),
  },
  {
    document: gateway,
    name: "Keep a fetch that lands after the sign-in generation changed",
    expectedRules: ["GenerationFence"],
    mutate: (spec) => spec.replace("IF f.gen = gen /\\ connected", "IF TRUE"),
  },
  {
    document: gateway,
    name: "Fetch while the rate limit holds reads back",
    expectedRules: ["BudgetRespected"],
    mutate: (spec) =>
      spec.replace(
        "/\\ connected /\\ flights = {} /\\ ~limited",
        "/\\ connected /\\ flights = {}",
      ),
  },
  {
    document: gateway,
    name: "Never tell open sheets that a fetch read something new",
    expectedRules: ["NoLostInvalidation"],
    mutate: (spec) =>
      spec.replace("/\\ notice' = (notice \\/ truth # told)", "/\\ notice' = notice"),
  },
  {
    document: sheet,
    name: "Keep what was shown when the read is refused",
    expectedRules: ["RefusalHasNoData"],
    mutate: (spec) =>
      spec.replace(
        "/\\ win' = [win EXCEPT !.has = FALSE, !.at = 0, !.inflight = FALSE,",
        "/\\ win' = [win EXCEPT !.inflight = FALSE,",
      ),
  },
  {
    document: sheet,
    name: "Apply any answer, whatever its sequence number and read time",
    expectedRules: ["ReadAtMonotone"],
    mutate: (spec) =>
      spec
        .replace("IF ~win.open \\/ r.seq # win.seq", "IF ~win.open")
        .replace("IF win.has /\\ r.at < win.at", "IF FALSE"),
  },
  {
    document: sheet,
    name: "Drop a change notice that comes while an ask is out",
    expectedRules: ["NoLostInvalidation"],
    mutate: (spec) =>
      spec.replace(
        "THEN /\\ win' = [win EXCEPT !.again = TRUE] /\\ UNCHANGED asks",
        "THEN UNCHANGED <<win, asks>>",
      ),
  },
]
