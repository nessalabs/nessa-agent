export const probes = [
  {
    document: "gateway-turn-posts",
    name: "Take any post as the answer, also one made before the person wrote into the turn",
    expectedRules: ["ThePersonIsAnswered"],
    mutate: (spec) =>
      spec.replace(
        `    IF wrote[t] = {} THEN posts[t] # {}\n    ELSE \\E p \\in posts[t] : \\A w \\in wrote[t] : p > w\nOwes`,
        `    posts[t] # {}\nOwes`,
      ),
  },
  {
    document: "gateway-turn-posts",
    name: "Take a post at the place the person's message went in as its answer",
    expectedRules: ["ThePersonIsAnswered"],
    mutate: (spec) =>
      spec.replace(
        `    ELSE \\E p \\in posts[t] : \\A w \\in wrote[t] : p > w\nOwes`,
        `    ELSE \\E p \\in posts[t] : \\A w \\in wrote[t] : p >= w\nOwes`,
      ),
  },
  {
    document: "gateway-turn-posts",
    name: "Judge a turn by who started it alone",
    expectedRules: ["ThePersonIsAnswered"],
    mutate: (spec) =>
      spec.replace(
        `Owes(t) == origin[t] = "person" \\/ wrote[t] # {}`,
        `Owes(t) == origin[t] = "person"`,
      ),
  },
  {
    document: "gateway-turn-posts",
    name: "Show the reply of every turn that posted nothing",
    expectedRules: ["BackgroundIsSilent"],
    mutate: (spec) =>
      spec.replace(`IF Owes(t) /\\ ~AnsweredAfter(t)`, `IF ~AnsweredAfter(t)`),
  },
  {
    document: "gateway-turn-posts",
    name: "Tell the agent a post shows before it is saved",
    expectedRules: ["ToldIsSaved"],
    mutate: (spec) =>
      spec.replace(
        `\\E p \\in posts[t] \\ told[t] : told'`,
        `\\E p \\in Places \\ told[t] : told'`,
      ),
  },
  {
    document: "gateway-turn-posts",
    name: "Keep a turn a restart ended looking like it works",
    expectedRules: ["EndedIsNotWorking"],
    mutate: (spec) =>
      spec.replace(
        `    IF st[t] \\notin Ended THEN "working"`,
        `    IF st[t] \\notin {"done"} THEN "working"`,
      ),
  },
]
