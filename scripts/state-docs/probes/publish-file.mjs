const outputs = "gateway-attachments-publish-a-file-to-outputs"
const again = "gateway-attachments-publish-the-same-file-again"
const bytes = "gateway-attachments-publish-a-file-keeps-its-bytes"

export const probes = [
  {
    document: outputs,
    name: "Record when any lease is live, not the call's own",
    expectedRules: ["RecordedUnderItsLease"],
    mutate: (spec) =>
      spec.replace(
        "Recordable(c) == lease.live /\\ lease.id = call[c].lease",
        "Recordable(c) == lease.live",
      ),
  },
  {
    document: outputs,
    name: "Let two calls read and record at once",
    expectedRules: ["ShowsNewestRead"],
    mutate: (spec) =>
      spec.replace(
        '/\\ call[c].st = "admitted" /\\ slot = None',
        '/\\ call[c].st = "admitted"',
      ),
  },
  {
    document: again,
    name: "Treat the same bytes as recorded when any earlier record has them",
    expectedRules: ["ShowsLastAnswered"],
    mutate: (spec) =>
      spec.replace(
        "Same(c) == records # <<>> /\\ Newest.v = call[c].v /\\ Newest.lease = call[c].lease",
        "Same(c) == \\E i \\in 1..Len(records): records[i].v = call[c].v /\\ records[i].lease = call[c].lease",
      ),
  },
  {
    document: bytes,
    name: "Take back bytes the call shared, not claimed",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "TakeBack(c) == {h \\in holds : ~(h.by = c /\\ call[c].claim)}",
        "TakeBack(c) == {h \\in holds : h.v # call[c].v}",
      ),
  },
  {
    document: bytes,
    name: "Keep the bytes when the record is refused",
    expectedRules: ["HeldOnlyIfRecorded"],
    mutate: (spec) =>
      spec.replace(
        "     \\/ /\\ holds' = TakeBack(c)\n        /\\ UNCHANGED recorded",
        "     \\/ UNCHANGED <<recorded, holds>>",
      ),
  },
  {
    document: bytes,
    name: "Keep the slot when a call is abandoned",
    expectedRules: ["SlotFreed"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ slot' = None\n  /\\ call' = [call EXCEPT ![c].st = \"done\"]\n  /\\ UNCHANGED <<disk, edits, recorded, deleted, closing, listed>>",
        '  /\\ call\' = [call EXCEPT ![c].st = "done"]\n  /\\ UNCHANGED <<disk, edits, recorded, deleted, closing, listed, slot>>',
      ),
  },
  {
    document: bytes,
    name: "Hold new bytes after a delete",
    expectedRules: ["NothingAfterDelete"],
    mutate: (spec) => spec.replace("LET fresh == ~deleted /\\ disk", "LET fresh == disk"),
  },
  {
    document: bytes,
    name: "Let go of every hold when the conversation closes",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ holds' = {h \\in holds : h.v \\in listed}\n",
        "  /\\ holds' = {}\n",
      ),
  },
  {
    document: bytes,
    name: "Close reads and lets go without keeping the publish slot",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ slot' = Closer /\\ listed' = recorded /\\ closing' = \"read\"\n  /\\ UNCHANGED <<disk, edits, call, recorded, holds, deleted>>",
          "  /\\ listed' = recorded /\\ closing' = \"read\"\n  /\\ UNCHANGED <<disk, edits, call, slot, recorded, holds, deleted>>",
        )
        .replace(
          "  /\\ slot' = None /\\ closing' = \"idle\" /\\ listed' = {}\n  /\\ UNCHANGED <<disk, edits, call, recorded, deleted>>",
          "  /\\ closing' = \"idle\" /\\ listed' = {}\n  /\\ UNCHANGED <<disk, edits, call, slot, recorded, deleted>>",
        ),
  },
  {
    document: bytes,
    name: "Close lists the files from a read that stops short of the end",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "/\\ listed' = recorded /\\ closing' = \"read\"",
        "/\\ listed' \\in SUBSET recorded /\\ closing' = \"read\"",
      ),
  },
]
