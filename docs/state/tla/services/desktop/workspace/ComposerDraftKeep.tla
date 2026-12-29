------------------------ MODULE ComposerDraftKeep ------------------------
EXTENDS Naturals, FiniteSets

VARIABLE s

NoDraft == [id |-> 0, words |-> {}]
Blank == [draft |-> NoDraft, rows |-> {}]
NoWrite == [on |-> FALSE, record |-> Blank]
RowWords(rows) == UNION {row.words : row \in rows}
WordsIn(record) == record.draft.words \cup RowWords(record.rows)
Ids(rows) == {row.id : row \in rows}

Init ==
    \E scope \in {"Send", "Edit"}:
        s = [scope |-> scope, open |-> TRUE, loaded |-> TRUE, runs |-> 1, ids |-> 0,
         typed |-> 0, now |-> Blank, returned |-> FALSE, dirty |-> FALSE, write |-> NoWrite, disk |-> Blank,
         net |-> {}, server |-> {}, known |-> {},
         cleared |-> {}, gone |-> FALSE, fault |-> "None"]

Editable == s.open /\ ~s.gone

Type ==
    /\ Editable /\ s.typed < 2
    /\ LET word == s.typed + 1
           fresh == s.now.draft.id = 0 \/ s.returned
           id == IF fresh THEN s.ids + 1 ELSE s.now.draft.id
       IN s' = [s EXCEPT !.typed = word, !.ids = IF fresh THEN @ + 1 ELSE @, !.dirty = TRUE,
                  !.returned = FALSE,
                  !.now.draft = [id |-> id, words |-> @.words \cup {word}]]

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

Settle(record, known) ==
    [draft |-> IF record.draft.id \in known THEN NoDraft ELSE record.draft,
     rows |-> {row \in record.rows : row.id \notin known}]

Transcript ==
    /\ Editable /\ s.known # Ids(s.server)
    /\ LET known == Ids(s.server)
           after == Settle(s.now, known)
       IN s' = [s EXCEPT !.known = known, !.now = after,
                  !.returned = @ /\ after.draft.id # 0,
                  !.dirty = @ \/ after # s.now]

Begin ==
    /\ s.open /\ s.loaded /\ s.dirty /\ ~s.write.on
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
    /\ s' = [(IF lands THEN Landed(s) ELSE s) EXCEPT !.open = FALSE, !.loaded = FALSE, !.now = Blank,
                      !.returned = FALSE, !.dirty = FALSE,
                      !.known = {}, !.write = NoWrite]

Open ==
    /\ ~s.open /\ s.net = {}
    /\ s' = [s EXCEPT !.open = TRUE, !.runs = @ + 1]

Joined(old, new) ==
    IF new.id = 0 THEN old ELSE [new EXCEPT !.words = @ \cup old.words]

Load ==
    /\ s.open /\ ~s.loaded
    /\ LET kept == IF s.gone THEN Blank ELSE Settle(s.disk, s.known)
           after == [draft |-> Joined(kept.draft, s.now.draft),
                     rows |-> kept.rows \cup s.now.rows]
       IN s' = [s EXCEPT !.loaded = TRUE, !.now = after, !.dirty = after # s.disk,
                  !.returned = s.now.draft.id = 0 /\ after.draft.id # 0,
                  !.fault = IF ~(WordsIn(s.now) \subseteq WordsIn(after)) THEN "TypedLost" ELSE @]

Delete ==
    /\ s.scope = "Edit" /\ Editable
    /\ s' = [s EXCEPT !.gone = TRUE, !.now = Blank, !.returned = FALSE, !.dirty = TRUE, !.net = {}]

Next ==
    /\ s.fault = "None"
    /\ \/ Type \/ Clear \/ Send \/ Transcript \/ Begin \/ Wrote \/ WriteFailed
       \/ Open \/ Load \/ Delete
       \/ \E lands \in BOOLEAN: Quit(lands)
       \/ \E row \in s.now.rows \cup s.net: Retry(row) \/ Deliver(row) \/ Lose(row)

WrittenWordsStayOnDisk == s.fault # "WrittenLost"
WrittenWordsComeBack == s.loaded /\ ~s.gone => Owed(s) \subseteq WordsIn(s.now)
ReadKeepsWhatWasTyped == s.fault # "TypedLost"
SentTextNeverReturns == s.loaded => s.now.draft.id \notin s.known
NoWordsDroppedByRepeat == s.fault # "WordsDropped"
DiskCatchesUp == s.loaded /\ ~s.dirty /\ ~s.write.on => WordsIn(s.disk) = WordsIn(s.now)
DeletedIsForgotten == s.gone /\ s.loaded /\ ~s.dirty /\ ~s.write.on => WordsIn(s.disk) = {}

=============================================================================
