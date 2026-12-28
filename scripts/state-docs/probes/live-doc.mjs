const sharing = "gateway-live-doc"
const versions = "gateway-live-doc-versions"
const cap = "gateway-live-doc-cap"
const whole = "gateway-live-doc-whole"

const without = (spec, ...steps) =>
  steps.reduce((text, step) => {
    if (!text.includes(` \\/ ${step}`)) throw new Error(`no step ${step}`)
    return text.replace(` \\/ ${step}`, "")
  }, spec)

export const probes = [
  {
    document: sharing,
    name: "Let a write from an earlier session land in the log",
    expectedRules: ["EndsTheSame", "SavedOnce"],
    mutate: (spec) =>
      without(spec, "EndAccess", "Leave", "Drop", "Crash").replace(
        "Fits(w) == ~dropped /\\ w.gen = owner",
        "Fits(w) == ~dropped",
      ),
  },
  {
    document: sharing,
    name: "Show a change to everyone as soon as it is merged, before it is saved",
    expectedRules: ["ShownIsKept"],
    mutate: (spec) =>
      spec.replace(
        "/\\ UNCHANGED <<storeVars, gen, open, memberVars>>",
        "/\\ have' = [q \\in People |-> IF conn[q] = gen THEN have[q] \\cup mem' ELSE have[q]]\n  /\\ UNCHANGED <<storeVars, gen, open, conn, acked, access>>",
      ),
  },
  {
    document: sharing,
    name: "Tell the person their change is saved before the log answers",
    expectedRules: ["SavedIsKept"],
    mutate: (spec) =>
      spec.replace(
        "/\\ UNCHANGED <<storeVars, gen, open, memberVars>>",
        "/\\ acked' = [acked EXCEPT ![p] = {Typed(p)}]\n  /\\ UNCHANGED <<storeVars, gen, open, conn, have, access>>",
      ),
  },
  {
    document: sharing,
    name: "Keep the session open after a write that was not saved",
    expectedRules: ["EndsTheSame"],
    mutate: (spec) =>
      without(spec, "EndAccess", "Leave", "Drop", "Crash").replace(
        "/\\ write # None /\\ Close",
        "/\\ write # None /\\ write' = None\n  /\\ UNCHANGED <<gen, open, mem, memberVars>>",
      ),
  },
  {
    document: sharing,
    name: "Take a change without asking for access, from a connection left open",
    expectedRules: ["NothingAfterAccessEnds"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ access[p]\n  /\\ late' = (late \\/ ~access[p])",
          "  /\\ late' = (late \\/ ~access[p])",
        )
        .replace(
          '  /\\ conn\' = [conn EXCEPT !["p2"] = 0]\n  /\\ UNCHANGED <<storeVars, flight, sessionVars, have, acked, late>>',
          "  /\\ UNCHANGED <<storeVars, flight, sessionVars, conn, have, acked, late>>",
        ),
  },
  {
    document: sharing,
    name: "Leave no tombstone, so a late write brings a deleted document's log back",
    expectedRules: ["GoneStaysGone"],
    mutate: (spec) =>
      spec.replace("Fits(w) == ~dropped /\\ w.gen = owner", "Fits(w) == w.gen = owner"),
  },
  {
    document: versions,
    name: "Apply an edit asked again without looking for its receipt",
    expectedRules: ["EditSavedOnce"],
    mutate: (spec) =>
      without(spec, "Copy", "Cut", "\\E op \\in Typing : Change(op)").replace(
        '/\\ Ready /\\ agent \\in {"idle", "asked"} /\\ "edit" \\notin mem',
        '/\\ Ready /\\ agent \\in {"idle", "asked"} /\\ Len(log) < 4',
      ),
  },
  {
    document: versions,
    name: "Put what people typed into the agent's version",
    expectedRules: ["AgentVersionIsItsEdit"],
    mutate: (spec) => spec.replace("(IF Unversioned THEN {People} ELSE {})", "{}"),
  },
  {
    document: versions,
    name: "Look for the edit's text in the newest version, not in the live text",
    expectedRules: ["EditFindsItsText"],
    mutate: (spec) =>
      without(spec, "Copy", "Restart").replace(
        '  /\\ IF "take" \\in mem\n',
        '  /\\ IF "take" \\in versions[Len(versions)].text\n',
      ),
  },
  {
    document: versions,
    name: "Make a version for a call that comes back late",
    expectedRules: ["VersionsAreSavedCopies"],
    mutate: (spec) =>
      without(spec, "Copy", "Restart", "Edit", "Answer")
        .replace('Typing == {"more", "take"}', 'Typing == {"more"}')
        .replace("  /\\ q.seq > seen\n", "  /\\ Len(versions) < 4\n")
        .replace("/\\ seen' = q.seq\n", "/\\ seen' = Max({seen, q.seq})\n"),
  },
  {
    document: versions,
    name: "Replace the log by a saved copy while a version is still owed",
    expectedRules: ["OwedCanBeMade"],
    mutate: (spec) =>
      without(spec, "Restart").replace(
        "/\\ Ready /\\ points = {} /\\ copied < Head1",
        "/\\ Ready /\\ copied < Head1",
      ),
  },
  {
    document: versions,
    name: "Tell the agent it is done once the edit is saved, before its version is made",
    expectedRules: ["AnsweredHasVersion"],
    mutate: (spec) =>
      spec.replace('"edit" \\in mem /\\ SeqOf("edit") <= seen', '"edit" \\in mem'),
  },
  {
    document: cap,
    name: "Call typing versioned when its version could not be made",
    expectedRules: ["TypingIsKept"],
    mutate: (spec) => spec.replace("versioned' = inAVersion", "versioned' = versioned"),
  },
  {
    document: cap,
    name: "Take someone else's version while typing is in none",
    expectedRules: ["TypingIsKept"],
    mutate: (spec) =>
      spec.replace("/\\ Settled\n  /\\ known < Len(store)", "/\\ known < Len(store)"),
  },
  {
    document: cap,
    name: "Count an owed version as made",
    expectedRules: ["DoneIsAVersion"],
    mutate: (spec) =>
      spec.replace(
        "/\\ versioned' = typed\n  /\\ UNCHANGED <<typed, text, inAVersion,",
        "/\\ versioned' = typed\n  /\\ inAVersion' = typed\n  /\\ UNCHANGED <<typed, text,",
      ),
  },
  {
    document: whole,
    name: "Save a whole document over the newest version, whatever was typed since",
    expectedRules: ["WholeReplacesWhatWasRead"],
    mutate: (spec) => spec.replace("  /\\ ~Unversioned\n", ""),
  },
  {
    document: whole,
    name: "Refuse a whole document without a version of the typing in its way",
    expectedRules: ["RefusedCanReadAgain"],
    mutate: (spec) =>
      spec
        .replace("  /\\ ~Unversioned\n", "")
        .replace("  /\\ IF base = Newest\n", "  /\\ IF base = Newest /\\ ~Unversioned\n"),
  },
  {
    document: whole,
    name: "Save a whole document asked again without looking for its receipt",
    expectedRules: ["WholeSavedOnce", "SavedIsNotRefused"],
    mutate: (spec) =>
      spec
        .replace("  /\\ Whole \\notin mem /\\ owed = 0\n", "")
        .replace("  /\\ ~Unversioned\n", ""),
  },
  {
    document: whole,
    name: "Tell the writer it is done before its version is made",
    expectedRules: ["AnsweredHasItsVersion"],
    mutate: (spec) =>
      spec.replace(
        "\\E i \\in 1..Newest : Whole \\in Text(versions[i])\n  /\\ state'",
        "Whole \\in mem\n  /\\ state'",
      ),
  },
]
