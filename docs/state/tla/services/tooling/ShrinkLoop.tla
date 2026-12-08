---- MODULE ShrinkLoop ----
EXTENDS Naturals, FiniteSets
CONSTANTS Steps, Budget, Tries

VARIABLES needed, best, cand, candOn, tries, spent, rejected, phase, written, wrote, early

vars == <<needed, best, cand, candOn, tries, spent, rejected, phase, written, wrote, early>>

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
  /\ early \in BOOLEAN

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
  /\ early = FALSE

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
  /\ UNCHANGED <<needed, best, spent, rejected, phase, written, wrote, early>>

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
  /\ UNCHANGED <<needed, cand, phase, written, wrote, early>>

Missed ==
  /\ candOn
  /\ tries < Tries
  /\ spent < Budget
  /\ spent' = spent + 1
  /\ IF tries + 1 = Tries
     THEN /\ rejected' = rejected \cup {cand}
          /\ candOn' = FALSE
          /\ tries' = 0
          /\ early' = (early \/ tries + 1 < Tries)
     ELSE /\ tries' = tries + 1
          /\ UNCHANGED <<rejected, candOn, early>>
  /\ UNCHANGED <<needed, best, cand, phase, written, wrote>>

OutOfBudget ==
  /\ candOn
  /\ spent = Budget
  /\ candOn' = FALSE
  /\ tries' = 0
  /\ UNCHANGED <<needed, best, cand, spent, rejected, phase, written, wrote, early>>

Settled == \A s \in best : best \ {s} \in rejected

Finish ==
  /\ phase = "shrinking"
  /\ ~candOn
  /\ (spent = Budget \/ Settled)
  /\ phase' = "done"
  /\ written' = best
  /\ wrote' = TRUE
  /\ UNCHANGED <<needed, best, cand, candOn, tries, spent, rejected, early>>

Next ==
  \/ \E c \in SUBSET Steps : Propose(c)
  \/ Reproduced
  \/ Missed
  \/ OutOfBudget
  \/ Finish

Spec == Init /\ [][Next]_vars

BestFails == needed \subseteq best

BestShrinks == best \subseteq Steps

TriesBounded == tries <= Tries

WithinBudget == spent <= Budget

RejectsAfterEveryTry == ~early

WrittenIsBest == (phase = "done" => (wrote /\ written = best)) /\ (wrote => phase = "done")

NothingAfterDone == phase = "done" => ~candOn

DoneIsLocalMinimum == (phase = "done" /\ spent < Budget) => Settled

NoDeadEnd == phase # "done" => ENABLED Next
====
