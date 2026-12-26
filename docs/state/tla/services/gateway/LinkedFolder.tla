---------------------------- MODULE LinkedFolder ----------------------------
\* One write of a chat on a box, to one folder on the person's computer.
\* `box` is what the box knows of the request, `home` what the computer does
\* with it. `link` is the project's link to the folder. An answer stays in
\* `sent` until the box has it. `home` is memory: a restart empties it.
\* `done` counts to two, which is enough to see a request done twice.
EXTENDS Naturals

CONSTANT MaxChanges

VARIABLES link, box, home, sent, noted, done, changes, wrong
vars == <<link, box, home, sent, noted, done, changes, wrong>>

Init ==
  /\ link = "none" /\ box = "asked" /\ home = "idle" /\ sent = "nothing"
  /\ noted = FALSE /\ done = 0 /\ changes = 0 /\ wrong = "nothing"

Link ==
  /\ link # "live" /\ changes < MaxChanges /\ home # "decided"
  /\ link' = "live" /\ changes' = changes + 1
  /\ UNCHANGED <<box, home, sent, noted, done, wrong>>
Unlink ==
  /\ link = "live" /\ changes < MaxChanges /\ home # "decided"
  /\ link' = "gone" /\ changes' = changes + 1
  /\ UNCHANGED <<box, home, sent, noted, done, wrong>>

HandOver(arrives) ==
  /\ box = "asked" /\ home = "idle" /\ box' = "taken"
  /\ home' = IF arrives THEN "has" ELSE "idle"
  /\ UNCHANGED <<link, sent, noted, done, changes, wrong>>
Decide ==
  /\ home = "has"
  /\ noted' = TRUE
  /\ IF link = "live"
       THEN home' = "decided" /\ UNCHANGED sent
       ELSE home' = "answered" /\ sent' = "refused"
  /\ UNCHANGED <<link, box, done, changes, wrong>>
Act ==
  /\ home = "decided" /\ done < 2
  /\ home' = "answered" /\ sent' = "done" /\ done' = done + 1
  /\ wrong' = IF link # "live" THEN "no link"
              ELSE IF ~noted THEN "not noted" ELSE wrong
  /\ UNCHANGED <<link, box, noted, changes>>
Hear ==
  /\ box = "taken" /\ sent # "nothing"
  /\ box' = sent /\ sent' = "nothing" /\ home' = "idle"
  /\ UNCHANGED <<link, noted, done, changes, wrong>>
Restart ==
  /\ home # "idle" /\ home' = "idle" /\ sent' = "nothing"
  /\ UNCHANGED <<link, box, noted, done, changes, wrong>>

NobodyCame ==
  /\ box = "asked" /\ box' = "unreached"
  /\ UNCHANGED <<link, home, sent, noted, done, changes, wrong>>
\* The computer asked again and named no such request, or stopped asking.
NoLongerThere ==
  /\ box = "taken" /\ box' = "unknown"
  /\ UNCHANGED <<link, home, sent, noted, done, changes, wrong>>
AnswerTooLate ==
  /\ box \in {"unknown"} /\ sent # "nothing" /\ sent' = "nothing" /\ home' = "idle"
  /\ UNCHANGED <<link, box, noted, done, changes, wrong>>

Next ==
  \/ Link \/ Unlink \/ (\E arrives \in BOOLEAN : HandOver(arrives)) \/ Decide \/ Act
  \/ Hear \/ Restart \/ NobodyCame \/ NoLongerThere \/ AnswerTooLate
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ link \in {"none", "live", "gone"}
  /\ box \in {"asked", "taken", "done", "refused", "unreached", "unknown"}
  /\ home \in {"idle", "has", "decided", "answered"}
  /\ sent \in {"nothing", "done", "refused"}
  /\ done \in 0..2 /\ changes \in 0..MaxChanges
OnlyWhileLinked == wrong # "no link"
NotedFirst == wrong # "not noted" /\ (sent = "refused" => noted)
AtMostOnce == done <= 1
SaysWhatHappened ==
  /\ (box = "done" => done = 1)
  /\ (box \in {"refused", "unreached"} => done = 0)
AlwaysEnds ==
  /\ (box = "asked" => ENABLED NobodyCame)
  /\ (box = "taken" => ENABLED NoLongerThere)
=============================================================================
