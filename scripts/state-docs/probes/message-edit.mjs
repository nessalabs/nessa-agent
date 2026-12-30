const document = "desktop-chat-edit-a-message-in-its-card"

export const probes = [
  {
    document,
    name: "Send only the button when the person changed the message",
    expectedRules: ["SentIsWhatWasShown"],
    mutate: (spec) =>
      spec.replace(
        "words |-> IF Shown = seen.draft THEN None ELSE Shown",
        "words |-> None",
      ),
  },
  {
    document,
    name: "Leave the sent words out when a later press did not type",
    expectedRules: ["SentIsWhatWasShown"],
    mutate: (spec) =>
      spec.replace(
        "words |-> IF Shown = seen.draft THEN None ELSE Shown",
        "words |-> edit",
      ),
  },
  {
    document,
    name: "Go back to the agent's text when the press's turn ends",
    expectedRules: ["SentIsWhatWasShown"],
    mutate: (spec) =>
      spec.replace(
        '!.version = @ + 1, !.status = "open"]',
        '!.version = @ + 1, !.status = "open", !.words = None]',
      ),
  },
  {
    document,
    name: "Drop the typing when the card changes",
    expectedRules: ["TypingIsKept"],
    mutate: (spec) =>
      spec.replace(
        "     /\\ edit' = IF settled \\/ pressed.taken THEN None ELSE edit\n",
        "     /\\ edit' = None\n",
      ),
  },
  {
    document,
    name: "Drop the typing when the press is refused",
    expectedRules: ["TypingIsKept"],
    mutate: (spec) =>
      spec.replace("edit' = IF taken THEN None ELSE edit", "edit' = None"),
  },
  {
    document,
    name: "Keep the typing after its press was taken",
    expectedRules: ["SentWordsDoNotReturn"],
    mutate: (spec) =>
      spec.replace("edit' = IF taken THEN None ELSE edit", "edit' = edit"),
  },
  {
    document,
    name: "Keep the typing when the answer to its press was lost",
    expectedRules: ["SentWordsDoNotReturn"],
    mutate: (spec) =>
      spec.replace(
        "edit' = IF settled \\/ pressed.taken THEN None ELSE edit",
        "edit' = IF settled THEN None ELSE edit",
      ),
  },
]
