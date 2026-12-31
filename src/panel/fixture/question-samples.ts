const field = (
  key: string,
  prompt: string,
  options: readonly (readonly [string, string?])[],
  more: { multiSelect?: boolean; required?: boolean } = {},
) => ({
  key,
  prompt,
  header: null,
  multiSelect: false,
  freeText: true,
  required: false,
  options: options.map(([label, description]) => ({
    value: label,
    label,
    description: description ?? null,
  })),
  ...more,
})

const asked = (message: string, questions: ReturnType<typeof field>[]) => [
  { questionSetId: "q", turnId: "run", questionId: "1", message, questions },
]

export const questionSamples = {
  one: asked("What do you want me to check on Claude?", [
    field("what", "What do you want me to check on Claude?", [
      ["The status page", "See if there is an outage or an incident."],
      ["claude.ai itself", "See if it loads and whether you are signed in."],
      ["News about Claude", "Search the web and open what matters."],
    ]),
  ]),
  three: asked("A few things before I plan the weekend", [
    field("when", "Which weekend works?", [
      ["January 9 to 11", "Quietest, and storms are likely."],
      ["January 16 to 18", "Your calendar is free from Friday noon."],
      ["Later in spring"],
    ]),
    field(
      "do",
      "What do you want to do there?",
      [
        ["Watch the storms"],
        ["Surf"],
        ["Hot springs", "A boat trip, most of a day."],
        ["Eat well"],
      ],
      { multiSelect: true },
    ),
    field("stay", "Where should you stay?", [
      ["By the beach", "Wake up to the water. Costs the most."],
      ["In town", "Walk to dinner, ten minutes from the beach."],
    ]),
  ]),
  many: asked("Which of these may I move to the Trash?", [
    field(
      "clear",
      "Which of these may I move to the Trash?",
      [
        ["Old installers", "31 files, 9.2 GB"],
        ["Screenshots older than a month", "140 files, 610 MB"],
        ["Duplicate files", "22 files, 1.4 GB"],
      ],
      { multiSelect: true },
    ),
  ]),
  long: asked("x".repeat(400), [
    field(
      "long",
      `Which of these ${"very ".repeat(40)}long things? ${"y".repeat(120)}`,
      Array.from({ length: 32 }, (_, index) => [
        `Option ${index + 1} ${"wide ".repeat(index % 5)}`,
        index % 2 ? "z".repeat(200) : undefined,
      ]),
    ),
  ]),
}
