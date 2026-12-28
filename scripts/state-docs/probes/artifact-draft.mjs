const draft = "desktop-workspace-artifact-draft"
const save = "desktop-workspace-artifact-draft-save"

export const probes = [
  {
    document: draft,
    name: "Load the newest over the draft on stale",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        '/\\ mem\' = [base |-> Newest, c |-> Merged.c, kept |-> Merged.kept]\n          /\\ conf\' = Merged.conf\n          /\\ dst\' = IF Merged.conf = {} THEN "editing" ELSE "conflict"',
        "/\\ mem' = [base |-> Newest, c |-> C(Newest), kept |-> {}]\n          /\\ conf' = {}\n          /\\ dst' = \"editing\"",
      ),
  },
  {
    document: draft,
    name: "Merge the person's deleted block as if untouched, so their deletion is lost",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        "  IF d[b] = a[b] THEN [v |-> n[b]",
        "  IF d[b] = a[b] \\/ d[b] = Del THEN [v |-> n[b]",
      ),
  },
  {
    document: draft,
    name: "Rebase on stale by moving the base without merging",
    expectedRules: ["NoSilentRebase"],
    mutate: (spec) =>
      spec.replace(
        "/\\ mem' = [base |-> Newest, c |-> Merged.c, kept |-> Merged.kept]",
        "/\\ mem' = [base |-> Newest, c |-> mem.c, kept |-> mem.kept]",
      ),
  },
  {
    document: draft,
    name: "Merge the agent's deleted block as if untouched, so the person's text silently undoes the deletion",
    expectedRules: ["NoSilentRebase"],
    mutate: (spec) =>
      spec.replace(
        "  ELSE IF n[b] = a[b] THEN",
        "  ELSE IF n[b] = a[b] \\/ n[b] = Del THEN",
      ),
  },
  {
    document: draft,
    name: "Keep mine without recording a replacement",
    expectedRules: ["NoSilentRebase"],
    mutate: (spec) =>
      spec.replace(
        "repl |-> mem.kept # {}, over |-> mem.kept]",
        "repl |-> FALSE, over |-> {}]",
      ),
  },
  {
    document: draft,
    name: "Reset every Keep mine on each stale answer",
    expectedRules: ["NoSilentRebase"],
    mutate: (spec) =>
      spec.replace(
        "/\\ mem' = [base |-> Newest, c |-> Merged.c, kept |-> Merged.kept]",
        "/\\ mem' = [base |-> Newest, c |-> Merged.c, kept |-> {}]",
      ),
  },
  {
    document: draft,
    name: "Keep mine marks the whole draft as replaced",
    expectedRules: ["KeepMineOnlyConflicts"],
    mutate: (spec) =>
      spec.replace(
        "/\\ mem' = [mem EXCEPT !.kept = @ \\cup {b}]",
        "/\\ mem' = [mem EXCEPT !.kept = Blk]",
      ),
  },
  {
    document: draft,
    name: "Count only the person's versions against the version cap",
    expectedRules: ["VersionCapHolds"],
    mutate: (spec) =>
      spec.replace(
        '     ELSE IF Newest >= VerCap\n     THEN dst\' = "cap"',
        '     ELSE IF Cardinality({i \\in 1..Newest : vers[i].src = "person"}) >= VerCap\n     THEN dst\' = "cap"',
      ),
  },
  {
    document: draft,
    name: "Commit when the draft differs from the last commit sent, not from its base",
    expectedRules: ["CommitsOnlyChanges"],
    mutate: (spec) =>
      spec.replace("Changed == mem.c # C(mem.base)", "Changed == mem.c # sent"),
  },
]

probes.push(
  {
    document: save,
    name: "Fail an autosave write without showing it",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        "     \\/ unsaved' = TRUE /\\ UNCHANGED disk",
        "     \\/ unsaved' = FALSE /\\ UNCHANGED disk",
      ),
  },
  {
    document: save,
    name: "Go back to the autosaved draft when the autosave write fails",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ mem' = m\n  /\\ \\/ disk' = m /\\ unsaved' = FALSE\n     \\/ unsaved' = TRUE /\\ UNCHANGED disk",
        "  /\\ \\/ mem' = m /\\ disk' = m /\\ unsaved' = FALSE\n     \\/ mem' = disk /\\ unsaved' = TRUE /\\ UNCHANGED disk",
      ),
  },
  {
    document: save,
    name: "Clear the draft on a committed answer even with edits typed since",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        "            IF mem.c = sent.c\n            THEN Clear",
        "            IF TRUE\n            THEN Clear",
      ),
  },
  {
    document: save,
    name: "Resend changed bytes under the request id of the commit whose answer was lost",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        'LET same == dst = "failed" /\\ mem.c = sent.c /\\ mem.base = sent.base',
        'LET same == dst = "failed"',
      ),
  },
  {
    document: save,
    name: "Clear the draft when no answer comes",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        '       [] ans.kind = "lost" ->\n            dst\' = "failed" /\\ UNCHANGED <<mem, disk, unsaved>>',
        '       [] ans.kind = "lost" ->\n            Clear',
      ),
  },
  {
    document: save,
    name: "Clear the draft when the version cap refuses it",
    expectedRules: ["DraftNeverDroppedSilently"],
    mutate: (spec) =>
      spec.replace(
        '       [] ans.kind = "version_limit_reached" ->\n            dst\' = "cap" /\\ UNCHANGED <<mem, disk, unsaved>>',
        '       [] ans.kind = "version_limit_reached" ->\n            Clear',
      ),
  },
)
