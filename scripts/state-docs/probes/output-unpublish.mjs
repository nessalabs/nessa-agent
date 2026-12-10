const unpublish = "gateway-output-unpublish"

export const probes = [
  {
    document: unpublish,
    name: "Record without checking the hold is still there",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "LET ok == FileOf[p] \\in held /\\ ArtOf[p] \\notin gone",
        "LET ok == ArtOf[p] \\notin gone",
      ),
  },
  {
    document: unpublish,
    name: "Let go of bytes a prompt still names",
    expectedRules: ["NamedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "LET asked == {g \\in owed : ~Owned(g)} \\ failed",
        "LET asked == {g \\in owed : ~\\E p \\in records : FileOf[p] = g} \\ failed",
      ),
  },
  {
    document: unpublish,
    name: "Let go of bytes another artifact still shows",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "Owned(g) == g \\in named \\/ \\E p \\in records : FileOf[p] = g",
        "Owned(g) == g \\in named",
      ),
  },
  {
    document: unpublish,
    name: "Remove by bytes, taking another artifact's record with them",
    expectedRules: ["OnlyItsArtifact"],
    mutate: (spec) =>
      spec.replace(
        "Removed(a) == {p \\in records : ArtOf[p] = a}",
        "Removed(a) == {p \\in records : FileOf[p] \\in {FileOf[q] : q \\in {r \\in Pubs : ArtOf[r] = a}}}",
      ),
  },
  {
    document: unpublish,
    name: "Remove only the newest version",
    expectedRules: ["UnpublishLeavesNothing"],
    mutate: (spec) =>
      spec.replace(
        "Removed(a) == {p \\in records : ArtOf[p] = a}",
        "Removed(a) == {p \\in records : ArtOf[p] = a /\\ \\A q \\in records : ArtOf[q] = a => q <= p}",
      ),
  },
  {
    document: unpublish,
    name: "Remove the records but keep the hold",
    expectedRules: ["UnpublishLeavesNothing", "NoHoldForgotten"],
    mutate: (spec) =>
      spec.replace(
        "        IN /\\ held' = held \\ asked",
        "        IN /\\ UNCHANGED held",
      ),
  },
  {
    document: unpublish,
    name: "Forget the files a failed release left owed",
    expectedRules: ["NoHoldForgotten"],
    mutate: (spec) =>
      spec.replace(
        "/\\ owed' = (owed \\cap failed) \\ {g \\in owed : Owned(g)}",
        "/\\ owed' = {}",
      ),
  },
  {
    document: unpublish,
    name: "Remove without saving the files it leaves owed",
    expectedRules: ["NoHoldForgotten"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ owed' = owed \\cup {g \\in {FileOf[p] : p \\in Removed(a)} :\n                  g \\notin named /\\ \\A p \\in records \\ Removed(a) : FileOf[p] # g}\n",
        "    /\\ owed' = owed\n",
      ),
  },
  {
    document: unpublish,
    name: "Check the artifact is not deleted when the bytes are kept, not when recorded",
    expectedRules: ["GoneNeverListed"],
    mutate: (spec) =>
      spec
        .replace("Tries == 2", "Tries == 1")
        .replace(
          "LET ok == FileOf[p] \\in held /\\ ArtOf[p] \\notin gone",
          "LET ok == FileOf[p] \\in held",
        )
        .replace(
          '    /\\ pub[p] = "idle"\n    /\\ held\' = held \\cup {FileOf[p]}',
          '    /\\ pub[p] = "idle" /\\ ArtOf[p] \\notin gone\n    /\\ held\' = held \\cup {FileOf[p]}',
        ),
  },
  {
    document: unpublish,
    name: "Remove the records without owing their comments",
    expectedRules: ["CommentsFollowArtifact"],
    mutate: (spec) =>
      spec
        .replace(
          "    /\\ cowed' = cowed \\cup ({a} \\cap comments)\n",
          "    /\\ UNCHANGED cowed\n",
        )
        .replace(
          "    /\\ UNCHANGED <<held, named, pub, claim, comments, since>>",
          "    /\\ UNCHANGED <<held, named, pub, claim, comments, since>>",
        ),
  },
  {
    document: unpublish,
    name: "Keep owed comment removals only until the lock is released",
    expectedRules: ["CommentsFollowArtifact"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ UNCHANGED <<records, named, pub, claim, tries, target, gone, comments,\n                   cowed, wrong>>",
        "    /\\ cowed' = {}\n    /\\ UNCHANGED <<records, named, pub, claim, tries, target, gone, comments,\n                   wrong>>",
      ),
  },
]
