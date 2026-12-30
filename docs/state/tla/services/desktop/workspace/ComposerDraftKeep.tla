------------------------ MODULE ComposerDraftKeep ------------------------
EXTENDS Naturals, FiniteSets

VARIABLE s

NoJoin == [id |-> 0, words |-> {}]
NoDraft == [id |-> 0, words |-> {}, joined |-> NoJoin]
Blank == [draft |-> NoDraft, rows |-> {}]
NoWrite == [on |-> FALSE, record |-> Blank]
RowWords(rows) == UNION {row.words : row \in rows}
WordsIn(record) == record.draft.words \cup RowWords(record.rows)
Ids(rows) == {row.id : row \in rows}

Init ==
    \E scope \in {"Send", "Edit", "Delete", "Route"}:
        s = [scope |-> scope, open |-> TRUE, loaded |-> TRUE, runs |-> 1, ids |-> 0,
         typed |-> 0, now |-> Blank, returned |-> FALSE, dirty |-> FALSE, write |-> NoWrite, disk |-> Blank,
         net |-> {}, server |-> {}, known |-> {},
         cleared |-> {}, gone |-> FALSE, learned |-> TRUE, here |-> TRUE, waiting |-> Blank, fault |-> "None"]

Editable == s.open /\ s.here /\ ~s.gone

Type ==
    /\ Editable /\ s.typed < 2
    /\ LET word == s.typed + 1
           fresh == s.now.draft.id = 0 \/ s.returned
           id == IF fresh THEN s.ids + 1 ELSE s.now.draft.id
       IN s' = [s EXCEPT !.typed = word, !.ids = IF fresh THEN @ + 1 ELSE @, !.dirty = TRUE,
                  !.returned = FALSE,
                  !.now.draft = [@ EXCEPT !.id = id, !.words = @ \cup {word}]]

Clear ==
    /\ s.scope = "Edit" /\ Editable /\ s.now.draft.id # 0
    /\ s' = [s EXCEPT !.now.draft = NoDraft, !.returned = FALSE, !.dirty = TRUE,
                      !.cleared = @ \cup s.now.draft.words]

Send ==
    /\ s.scope = "Send" /\ Editable /\ s.now.draft.id # 0 /\ s.now.rows = {}
    /\ LET row == [id |-> s.now.draft.id, words |-> s.now.draft.words]
       IN s' = [s EXCEPT !.now.draft = NoDraft, !.returned = FALSE, !.now.rows = @ \cup {row},
                  !.net = @ \cup {row}, !.dirty = TRUE]

Retry(row) ==
    /\ Editable /\ s.loaded /\ s.runs = 2 /\ row \in s.now.rows \ s.net
    /\ s' = [s EXCEPT !.net = @ \cup {row}]

Deliver(row) ==
    /\ row \in s.net
    /\ LET held == {other \in s.server : other.id = row.id}
           repeat == held # {}
       IN s' = [s EXCEPT !.net = @ \ {row},
                  !.server = IF repeat THEN @ ELSE @ \cup {row},
                  !.fault = IF repeat /\ ~(row.words \subseteq RowWords(held)) THEN "WordsDropped" ELSE @]

Lose(row) ==
    /\ ~s.open /\ row \in s.net
    /\ s' = [s EXCEPT !.net = @ \ {row}]

Unjoined(draft, known) ==
    IF draft.joined.id \in known
    THEN [draft EXCEPT !.words = @ \ draft.joined.words, !.joined = NoJoin]
    ELSE draft

Settle(record, known) ==
    [draft |-> IF record.draft.id \in known THEN NoDraft ELSE Unjoined(record.draft, known),
     rows |-> {row \in record.rows : row.id \notin known}]

Transcript ==
    /\ Editable /\ s.known # Ids(s.server)
    /\ LET known == Ids(s.server)
           after == Settle(s.now, known)
       IN s' = [s EXCEPT !.known = known, !.now = after,
                  !.returned = @ /\ after.draft.id # 0,
                  !.dirty = @ \/ after # s.now]

Begin ==
    /\ s.open /\ s.loaded /\ s.dirty /\ ~s.write.on /\ s.waiting = Blank
    /\ s' = [s EXCEPT !.write = [on |-> TRUE, record |-> s.now], !.dirty = FALSE]

Owed(state) == WordsIn(state.disk) \ (state.cleared \cup RowWords(state.server))

Landed(state) ==
    [state EXCEPT !.disk = state.write.record,
                  !.fault = IF state.gone \/ Owed(state) \subseteq WordsIn(state.write.record)
                            THEN @ ELSE "WrittenLost"]

Wrote ==
    /\ s.write.on /\ s.open
    /\ s' = [Landed(s) EXCEPT !.write = NoWrite]

WriteFailed ==
    /\ s.scope = "Edit" /\ s.write.on /\ s.open
    /\ s' = [s EXCEPT !.write = NoWrite, !.dirty = TRUE]

Quit(lands) ==
    /\ s.open /\ s.runs < 2
    /\ lands => s.write.on
    /\ s' = [(IF lands THEN Landed(s) ELSE s) EXCEPT !.open = FALSE, !.loaded = FALSE, !.learned = FALSE, !.now = Blank,
                      !.waiting = Blank,
                      !.returned = FALSE, !.dirty = FALSE,
                      !.known = {}, !.write = NoWrite]

Open ==
    /\ ~s.open /\ s.net = {}
    /\ \E here \in (IF s.scope = "Route" THEN BOOLEAN ELSE {TRUE}):
        s' = [s EXCEPT !.open = TRUE, !.runs = @ + 1, !.here = here]

Joined(old, new) ==
    IF new.id = 0 THEN old ELSE [new EXCEPT !.words = @ \cup old.words,
                     !.joined = [id |-> old.id, words |-> old.words]]

GiveBack(state, record) ==
    LET kept == Settle(record, state.known)
        after == [draft |-> Joined(kept.draft, state.now.draft),
                  rows |-> kept.rows \cup state.now.rows]
    IN [state EXCEPT !.now = after, !.waiting = Blank, !.dirty = after # state.disk,
          !.returned = state.now.draft.id = 0 /\ after.draft.id # 0,
          !.fault = IF ~(WordsIn(state.now) \subseteq WordsIn(after)) THEN "TypedLost" ELSE @]

Load ==
    /\ s.open /\ ~s.loaded
    /\ LET read == [s EXCEPT !.loaded = TRUE]
       IN s' = IF s.here THEN GiveBack(read, s.disk)
               ELSE [read EXCEPT !.waiting = s.disk, !.dirty = TRUE]

Leave ==
    /\ s.scope = "Route" /\ s.open /\ s.here /\ s.runs = 1 /\ s.typed = 1
    /\ s' = [s EXCEPT !.here = FALSE]

Arrive ==
    /\ s.open /\ ~s.here
    /\ LET back == [s EXCEPT !.here = TRUE]
       IN s' = IF s.waiting = Blank THEN back ELSE GiveBack(back, s.waiting)

Unlist ==
    /\ s.scope = "Delete" /\ s.open /\ s.learned /\ s.runs = 1 /\ s.typed = 1
    /\ s' = [s EXCEPT !.learned = FALSE]

Delete ==
    /\ s.scope = "Delete" /\ ~s.gone /\ s.typed > 0
    /\ s' = [s EXCEPT !.gone = TRUE, !.learned = FALSE]

Learn(asked) ==
    /\ s.scope = "Delete" /\ s.open /\ s.loaded /\ ~s.learned
    /\ LET forget == asked /\ s.gone
       IN s' = [s EXCEPT !.learned = asked,
                  !.now = IF forget THEN Blank ELSE @,
                  !.returned = @ /\ ~forget,
                  !.dirty = @ \/ forget]

Next ==
    /\ s.fault = "None"
    /\ \/ Type \/ Clear \/ Send \/ Transcript \/ Begin \/ Wrote \/ WriteFailed
       \/ Open \/ Load \/ Leave \/ Arrive \/ Unlist \/ Delete
       \/ \E asked \in BOOLEAN: Learn(asked)
       \/ \E lands \in BOOLEAN: Quit(lands)
       \/ \E row \in s.now.rows \cup s.net: Retry(row) \/ Deliver(row) \/ Lose(row)

WrittenWordsStayOnDisk == s.fault # "WrittenLost"
WrittenWordsComeBack ==
    s.loaded /\ ~s.gone =>
        /\ Owed(s) \subseteq WordsIn(s.now) \cup WordsIn(s.waiting)
        /\ s.here => s.waiting = Blank
ReadKeepsWhatWasTyped == s.fault # "TypedLost"
SentTextNeverReturns ==
    s.loaded => {s.now.draft.id, s.now.draft.joined.id} \cap s.known = {}
NoWordsDroppedByRepeat == s.fault # "WordsDropped"
DiskCatchesUp == s.loaded /\ s.waiting = Blank /\ ~s.dirty /\ ~s.write.on => WordsIn(s.disk) = WordsIn(s.now)
DeletedIsForgotten == s.gone /\ s.learned /\ s.loaded /\ ~s.dirty /\ ~s.write.on => WordsIn(s.disk) = {}

=============================================================================
