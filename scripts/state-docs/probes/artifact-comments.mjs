const comments = "gateway-artifact-comments"
const chatDelete = "gateway-artifact-comments-chat-delete"

export const probes = [
  {
    document: comments,
    name: "Unpublish without owing the artifact's comments",
    expectedRules: ["CommentsNameListedArtifact"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ listed /\\ listed' = FALSE /\\ owed' = TRUE\n  /\\ UNCHANGED <<newest, req, store>>",
        "  /\\ listed /\\ listed' = FALSE\n  /\\ UNCHANGED <<newest, owed, req, store>>",
      ),
  },
  {
    document: comments,
    name: "Accept a comment on a version the artifact does not have",
    expectedRules: ["CommentsNameListedArtifact"],
    mutate: (spec) =>
      spec.replace(
        "IF req[r].ver = 0 THEN 1..newest ELSE {req[r].ver}",
        "IF req[r].ver = 0 THEN 1..(newest + 1) ELSE {req[r].ver}",
      ),
  },
  {
    document: comments,
    name: "Check the artifact in the session read only, with no tombstone in the store",
    expectedRules: ["NothingAfterGone"],
    mutate: (spec) =>
      spec.replace("  /\\ r \\notin receipt /\\ ~tomb\n", "  /\\ r \\notin receipt\n"),
  },
  {
    document: comments,
    name: "Take a reply's thread from the request without finding it in the store",
    expectedRules: ["RepliesOnExistingThread"],
    mutate: (spec) =>
      spec
        .replace(
          'ELSE \\E t \\in IF req[r].thread = "none" THEN Ids \\ {"t1"} ELSE {req[r].thread} \\cap Ids :',
          'ELSE \\E t \\in IF req[r].thread = "none" THEN {"t0"} ELSE {req[r].thread} :',
        )
        .replace(
          "THEN req[r].thread \\in Ids /\\ Cardinality(RepliesOf(req[r].thread)) < MaxReplies",
          "THEN Cardinality(RepliesOf(req[r].thread)) < MaxReplies",
        ),
  },
  {
    document: comments,
    name: "Remove the threads but keep their replies",
    expectedRules: ["RepliesOnExistingThread"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ threads' = {} /\\ replies' = {} /\\ tomb' = TRUE\n",
          "  /\\ threads' = {} /\\ tomb' = TRUE\n",
        )
        .replace(
          "  /\\ UNCHANGED <<listed, newest, req, receipt, log>>",
          "  /\\ UNCHANGED <<listed, newest, req, receipt, log, replies>>",
        ),
  },
  {
    document: comments,
    name: "Count only open threads against the thread cap",
    expectedRules: ["LimitsHold"],
    mutate: (spec) =>
      spec.replace(
        "IF r \\in Adds THEN Cardinality(threads) < MaxThreads",
        "IF r \\in Adds THEN Cardinality({t \\in threads : ~t.resolved}) < MaxThreads",
      ),
  },
  {
    document: comments,
    name: "Write a retried add again instead of answering its receipt",
    expectedRules: ["RetryNoDuplicate"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ r \\notin receipt /\\ ~tomb\n",
        "  /\\ (r \\in Adds \\/ r \\notin receipt) /\\ ~tomb\n",
      ),
  },
  {
    document: comments,
    name: "Resolve a retried request again instead of answering its receipt",
    expectedRules: ["RetryNoDuplicate"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ r \\notin receipt /\\ ~tomb\n",
        "  /\\ (r \\in Ress \\/ r \\notin receipt) /\\ ~tomb\n",
      ),
  },
  {
    document: chatDelete,
    name: "Delete the chat without owing its comments",
    expectedRules: ["CommentsFollowChat"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ chat /\\ chat' = FALSE /\\ owed' = TRUE\n  /\\ UNCHANGED <<threads,",
        "  /\\ chat /\\ chat' = FALSE\n  /\\ UNCHANGED <<owed, threads,",
      ),
  },
  {
    document: chatDelete,
    name: "Keep only the artifact's tombstone, not the chat's",
    expectedRules: ["NothingAfterChatGone"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ IF ~tomb /\\ (r = "r1" => threads # {})',
        '  /\\ IF (r = "r1" => threads # {})',
      ),
  },
]
