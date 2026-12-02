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
  {
    document: gateway,
    name: "Hold every fetch's read as fresh, even when a webhook came while it ran",
    expectedRules: ["WebhookHonoured"],
    mutate: (spec) =>
      spec.replace(
        "fresh |-> f.mark = hooks, mark |-> f.mark]",
        "fresh |-> TRUE, mark |-> f.mark]",
      ),
  },
  {
    document: gateway,
    name: "Tell the ask that waited on a fetch it is fresh even when a webhook came while it ran",
    expectedRules: ["AnswerHonoursWebhook"],
    mutate: (spec) =>
      spec.replace(
        "answered' = [fresh |-> cache'.fresh, mark |-> f.mark]",
        "answered' = [fresh |-> TRUE, mark |-> f.mark]",
      ),
  },
  {
    document: gateway,
    name: "Let a webhook leave the held read fresh",
    expectedRules: ["WebhookHonoured"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ cache' = [cache EXCEPT !.fresh = FALSE]\n  /\\ notice' = (notice \\/ cache.has)",
        "  /\\ UNCHANGED cache\n  /\\ notice' = (notice \\/ cache.has)",
      ),
  },
  {
    document: "gateway-github-read-budget",
    name: "Send while GitHub's rate limit holds reads back",
    expectedRules: ["NoSendWhilePaused"],
    mutate: (spec) =>
      spec.replace("  /\\ ~paused /\\ reads < MaxReads", "  /\\ reads < MaxReads"),
  },
  {
    document: "gateway-github-read-budget",
    name: "Hold a 200 read with a token the sign-in no longer holds",
    expectedRules: ["CacheIsTokens"],
    mutate: (spec) =>
      spec.replace(
        "IF got # 0 /\\ f.tok = tok\n                  THEN cache' = [has |-> TRUE, tok |-> tok, ver |-> got]",
        "IF got # 0\n                  THEN cache' = [has |-> TRUE, tok |-> f.tok, ver |-> got]",
      ),
  },
  {
    document: "gateway-github-read-budget",
    name: "Pause the new token on an old token's rate limit",
    expectedRules: ["PauseIsTokens"],
    mutate: (spec) =>
      spec.replace(
        "IF f.tok = tok THEN paused' = TRUE /\\ pausedTok' = tok",
        "IF TRUE THEN paused' = TRUE /\\ pausedTok' = f.tok",
      ),
  },
  {
    document: "gateway-github-read-budget",
    name: "Serve a 304 whatever is held now, not the body the ETag was sent for",
    expectedRules: ["ServedIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        "body == IF got = 0 THEN f.etag ELSE got",
        "body == IF got = 0 THEN (IF cache.has THEN cache.ver ELSE f.etag) ELSE got",
      ),
  },
  {
    document: "gateway-issue-scan-clock",
    name: "Start the scan on this machine's clock",
    expectedRules: ["NoEditLost"],
    mutate: (spec) =>
      spec.replace("  /\\ wm' = g - Margin", "  /\\ wm' = Local(began) - Margin"),
  },
]
