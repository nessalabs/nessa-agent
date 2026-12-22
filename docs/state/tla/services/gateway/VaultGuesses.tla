---- MODULE VaultGuesses ----
EXTENDS Naturals
CONSTANTS Free, Most
VARIABLES saved, before, asking, trying, waiting, up, wrongs, owed
vars == <<saved, before, asking, trying, waiting, up, wrongs, owed>>

Up1(n) == IF n < Most THEN n + 1 ELSE Most
Due(n) == n >= Free

TypeOK ==
  /\ saved \in 0..Most /\ before \in 0..Most /\ wrongs \in 0..Most
  /\ asking \in BOOLEAN
  /\ trying \in {"none", "wrong", "right"}
  /\ waiting \in BOOLEAN /\ up \in BOOLEAN /\ owed \in BOOLEAN

Init ==
  /\ saved = 0 /\ before = 0 /\ wrongs = 0
  /\ asking = FALSE
  /\ trying = "none" /\ waiting = FALSE /\ up = TRUE /\ owed = FALSE

Ask ==
  /\ up /\ ~asking
  /\ asking' = TRUE
  /\ UNCHANGED <<saved, before, trying, waiting, up, wrongs, owed>>

NoAnswer ==
  /\ asking
  /\ asking' = FALSE
  /\ UNCHANGED <<saved, before, trying, waiting, up, wrongs, owed>>

Admit(guess) ==
  /\ up /\ asking /\ trying = "none" /\ ~waiting
  /\ asking' = FALSE
  /\ before' = saved
  /\ saved' = Up1(saved)
  /\ trying' = guess
  /\ UNCHANGED <<waiting, up, wrongs, owed>>

Wrong ==
  /\ up /\ trying = "wrong"
  /\ wrongs' = Up1(wrongs)
  /\ waiting' = Due(saved)
  /\ owed' = Due(Up1(wrongs))
  /\ trying' = "none"
  /\ UNCHANGED <<asking, saved, before, up>>

Right ==
  /\ up /\ trying = "right"
  /\ asking' = FALSE
  /\ saved' = 0 /\ wrongs' = 0 /\ waiting' = FALSE /\ owed' = FALSE
  /\ trying' = "none"
  /\ UNCHANGED <<before, up>>

RightNotSaved ==
  /\ up /\ trying = "right"
  /\ asking' = FALSE
  /\ wrongs' = 0 /\ owed' = FALSE /\ waiting' = FALSE
  /\ trying' = "none"
  /\ UNCHANGED <<saved, before, up>>

NeverJudged ==
  /\ up /\ trying # "none"
  /\ saved' = before
  /\ trying' = "none"
  /\ UNCHANGED <<asking, before, waiting, up, wrongs, owed>>

Elapse ==
  /\ up /\ waiting
  /\ waiting' = FALSE /\ owed' = FALSE
  /\ UNCHANGED <<asking, saved, before, trying, up, wrongs>>

Stop(learned) ==
  /\ up
  /\ asking' = FALSE
  /\ up' = FALSE /\ waiting' = FALSE /\ trying' = "none"
  /\ wrongs' = IF learned /\ trying = "wrong" THEN Up1(wrongs) ELSE wrongs
  /\ owed' = (owed \/ (learned /\ trying = "wrong" /\ Due(Up1(wrongs))))
  /\ UNCHANGED <<saved, before>>

Start ==
  /\ ~up
  /\ up' = TRUE
  /\ waiting' = Due(saved)
  /\ UNCHANGED <<asking, saved, before, trying, wrongs, owed>>

RecoveryCode ==
  /\ up /\ trying = "none"
  /\ asking' = FALSE
  /\ saved' = 0 /\ wrongs' = 0 /\ waiting' = FALSE /\ owed' = FALSE
  /\ UNCHANGED <<before, trying, up>>

WrongRecoveryCode ==
  /\ up /\ trying = "none"
  /\ UNCHANGED vars

Next ==
  \/ Ask \/ NoAnswer
  \/ RecoveryCode \/ WrongRecoveryCode
  \/ Admit("wrong") \/ Admit("right")
  \/ Wrong \/ Right \/ RightNotSaved \/ NeverJudged
  \/ Elapse \/ Stop(TRUE) \/ Stop(FALSE) \/ Start

Spec == Init /\ [][Next]_vars

EveryWrongTryIsCounted == wrongs <= saved
RecoveryNeverWaits == (up /\ trying = "none") => ENABLED RecoveryCode
NoTryBeforeTheWaitEnds == trying # "none" => ~owed
====
