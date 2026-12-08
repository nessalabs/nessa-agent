---- MODULE ShrinkLoop ----
EXTENDS Naturals, FiniteSets
CONSTANTS Steps, Budget, Tries

VARIABLES needed, best, cand, candOn, tries, spent, rejected, phase, written, wrote, missesAtReject, aborted

vars == <<needed, best, cand, candOn, tries, spent, rejected, phase, written, wrote, missesAtReject, aborted>>

TypeOK ==
  /\ needed \in SUBSET Steps
  /\ best \in SUBSET Steps
  /\ cand \in SUBSET Steps
  /\ candOn \in BOOLEAN
  /\ tries \in 0..Tries
  /\ spent \in 0..(Budget + Tries)
  /\ rejected \in SUBSET SUBSET Steps
  /\ phase \in {"shrinking", "done"}
  /\ written \in SUBSET Steps
  /\ wrote \in BOOLEAN
  /\ missesAtReject \in 0..Tries
  /\ aborted \in BOOLEAN

Init ==
  /\ needed \in SUBSET Steps
  /\ best = Steps
  /\ cand = {}
  /\ candOn = FALSE
  /\ tries = 0
  /\ spent = 0
  /\ rejected = {}
  /\ phase = "shrinking"
  /\ written = {}
  /\ wrote = FALSE
  /\ missesAtReject = 0
  /\ aborted = FALSE

Propose(c) ==
  /\ phase = "shrinking"
  /\ ~candOn
  /\ spent < Budget
  /\ c \subseteq best
  /\ c # best
  /\ c \notin rejected
  /\ cand' = c
  /\ candOn' = TRUE
  /\ tries' = 0
  /\ UNCHANGED <<needed, best, spent, rejected, phase, written, wrote, missesAtReject, aborted>>

Reproduced ==
  /\ candOn
  /\ tries < Tries
  /\ spent < Budget
  /\ needed \subseteq cand
  /\ spent' = spent + 1
  /\ best' = cand
  /\ candOn' = FALSE
  /\ tries' = 0
  /\ rejected' = {}
  /\ UNCHANGED <<needed, cand, phase, written, wrote, missesAtReject, aborted>>

Missed ==
  /\ candOn
  /\ tries < Tries
  /\ spent < Budget
  /\ spent' = spent + 1
  /\ IF tries + 1 = Tries
     THEN /\ rejected' = rejected \cup {cand}
          /\ candOn' = FALSE
          /\ tries' = 0
          /\ missesAtReject' = tries + 1
     ELSE /\ tries' = tries + 1
          /\ UNCHANGED <<rejected, candOn, missesAtReject>>
  /\ UNCHANGED <<needed, best, cand, phase, written, wrote, aborted>>

OutOfBudget ==
  /\ candOn
  /\ spent = Budget
  /\ candOn' = FALSE
  /\ tries' = 0
  /\ UNCHANGED <<needed, best, cand, spent, rejected, phase, written, wrote, missesAtReject, aborted>>

Settled == \A s \in best : best \ {s} \in rejected

Finish ==
  /\ phase = "shrinking"
  /\ ~candOn
  /\ (spent = Budget \/ Settled)
  /\ phase' = "done"
  /\ written' = best
  /\ wrote' = TRUE
  /\ UNCHANGED <<needed, best, cand, candOn, tries, spent, rejected, missesAtReject, aborted>>

Abort ==
  /\ phase = "shrinking"
  /\ phase' = "done"
  /\ aborted' = TRUE
  /\ candOn' = FALSE
  /\ tries' = 0
  /\ written' = best
  /\ wrote' = TRUE
  /\ UNCHANGED <<needed, best, cand, spent, rejected, missesAtReject>>

Next ==
  \/ \E c \in SUBSET Steps : Propose(c)
  \/ Reproduced
  \/ Missed
  \/ OutOfBudget
  \/ Finish
  \/ Abort

Spec == Init /\ [][Next]_vars

BestFails == needed \subseteq best

BestShrinks == best \subseteq Steps

TriesBounded == tries <= Tries

WithinBudget == spent <= Budget

RejectsAfterEveryTry == missesAtReject \in {0, Tries}

WrittenIsBest == (phase = "done" => (wrote /\ written = best)) /\ (wrote => phase = "done")

NothingAfterDone == phase = "done" => ~candOn

DoneIsLocalMinimum == (phase = "done" /\ spent < Budget /\ ~aborted) => Settled

AbortOnlyEnds == aborted => phase = "done"

NoDeadEnd == phase # "done" => ENABLED Next
====
