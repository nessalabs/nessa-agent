------------------------- MODULE CloudBoxMachine -------------------------
EXTENDS Naturals
CONSTANTS Tries, Requests
Keys == 1..Tries
Stranger == 0
Machines == Keys \cup {Stranger}

VARIABLES phase, n, op, req, vm, retired, used, asked, told, own, wrong
vars == <<phase, n, op, req, vm, retired, used, asked, told, own, wrong>>

Allowed(k) == IF k = 1 THEN Requests ELSE 1

Listed == {"Asking", "SettingUp", "Ready", "Refused", "Removing", "Failed"}
Keeping == {"SettingUp", "Ready", "Refused"}

Init == /\ phase = "None" /\ n = 0 /\ op = "idle"
        /\ req = [k \in Keys |-> 0] /\ vm = [k \in Machines |-> IF k = Stranger THEN 1 ELSE 0]
        /\ retired = {} /\ used = {} /\ asked = FALSE /\ told = FALSE /\ own = FALSE /\ wrong = "nothing"

SaveKey == /\ op = "idle" /\ phase \in {"None", "Failed"} /\ n < Tries
           /\ n' = n + 1 /\ phase' = "Asking" /\ op' = "creating"
           /\ UNCHANGED <<req, vm, retired, used, asked, told, own, wrong>>
AskAgain == /\ op = "idle" /\ phase = "Asking" /\ op' = "creating"
            /\ UNCHANGED <<phase, n, req, vm, retired, used, asked, told, own, wrong>>
Send == /\ op = "creating" /\ n \notin retired /\ req[n] + vm[n] < Allowed(n)
        /\ req' = [req EXCEPT ![n] = @ + 1]
        /\ UNCHANGED <<phase, n, op, vm, retired, used, asked, told, own, wrong>>
AnswerGood == /\ op = "creating" /\ vm[n] > 0 /\ op' = "answered"
              /\ UNCHANGED <<phase, n, req, vm, retired, used, asked, told, own, wrong>>
SaveGood == /\ op = "answered" /\ phase' = "SettingUp" /\ op' = "readying" /\ own' = (vm[n] > 0)
            /\ UNCHANGED <<n, req, vm, retired, used, asked, told, wrong>>
SaveNeverUsed == /\ op = "creating" /\ phase' = "Removing" /\ op' = "removing"
                 /\ UNCHANGED <<n, req, vm, retired, used, asked, told, own, wrong>>

GetReady == /\ op = "idle" /\ phase \in Keeping /\ op' = "readying"
            /\ UNCHANGED <<phase, n, req, vm, retired, used, asked, told, own, wrong>>
Use == /\ op = "readying" /\ vm[n] > 0 /\ own /\ used' = used \cup {n}
       /\ wrong' = (IF op = "readying" /\ ~own THEN "another machine" ELSE wrong)
       /\ UNCHANGED <<phase, n, op, req, vm, retired, asked, told, own>>
SaveReady == /\ op = "readying" /\ n \in used /\ vm[n] > 0 /\ own /\ phase' = "Ready" /\ op' = "idle"
             /\ UNCHANGED <<n, req, vm, retired, used, asked, told, own, wrong>>
SaveRefused == /\ op = "readying" /\ phase' = "Refused" /\ op' = "idle"
               /\ UNCHANGED <<n, req, vm, retired, used, asked, told, own, wrong>>
SeenAgain == /\ op = "idle" /\ phase = "Refused" /\ vm[n] > 0 /\ own
             /\ phase' = (IF n \in used THEN "Ready" ELSE "SettingUp")
             /\ UNCHANGED <<n, op, req, vm, retired, used, asked, told, own, wrong>>

PersonRemoves == /\ op = "idle" /\ phase \in Listed /\ (phase = "Removing" => ~asked)
                 /\ asked' = TRUE /\ phase' = "Removing" /\ op' = "removing"
                 /\ UNCHANGED <<n, req, vm, retired, used, told, own, wrong>>
Resume == /\ op = "idle" /\ phase = "Removing" /\ op' = "removing"
          /\ UNCHANGED <<phase, n, req, vm, retired, used, asked, told, own, wrong>>
Retire == /\ op = "removing" /\ n \notin retired /\ retired' = retired \cup {n} /\ told' = FALSE /\ own' = FALSE
          /\ UNCHANGED <<phase, n, op, req, vm, used, asked, wrong>>
Deleting(k) == /\ vm' = [vm EXCEPT ![k] = @ - 1]
               /\ wrong' = (IF k \in used /\ ~asked THEN "work deleted" ELSE wrong)
Delete == /\ op = "removing" /\ n \in retired /\ vm[n] > 0 /\ Deleting(n)
          /\ UNCHANGED <<phase, n, op, req, retired, used, asked, told, own>>
SaveRemoved == /\ op = "removing" /\ n \in retired /\ vm[n] = 0
               /\ phase' = (IF asked THEN "Removed" ELSE "Failed") /\ op' = "idle"
               /\ wrong' = (IF vm[n] > 0 THEN "not gone" ELSE wrong)
               /\ UNCHANGED <<n, req, vm, retired, used, asked, told, own>>

Sweep(k) == /\ vm[k] > 0 /\ k \in retired /\ Deleting(k)
            /\ UNCHANGED <<phase, n, op, req, retired, used, asked, told, own>>
Tell == /\ phase \in Keeping /\ told' = (vm[n] > 1)
        /\ UNCHANGED <<phase, n, op, req, vm, retired, used, asked, own, wrong>>

Nessa == SaveKey \/ AskAgain \/ Send \/ AnswerGood \/ SaveGood \/ SaveNeverUsed
         \/ GetReady \/ Use \/ SaveReady \/ SaveRefused \/ SeenAgain \/ PersonRemoves
         \/ Resume \/ Retire \/ Delete \/ SaveRemoved \/ Tell
         \/ (\E k \in Machines : Sweep(k))

Land(k) == /\ req[k] > 0 /\ req' = [req EXCEPT ![k] = @ - 1] /\ vm' = [vm EXCEPT ![k] = @ + 1]
           /\ UNCHANGED <<phase, n, op, retired, used, asked, told, own, wrong>>
GetLost(k) == /\ req[k] > 0 /\ req' = [req EXCEPT ![k] = @ - 1]
              /\ UNCHANGED <<phase, n, op, vm, retired, used, asked, told, own, wrong>>
Vanish(k) == /\ vm[k] > 0 /\ vm' = [vm EXCEPT ![k] = @ - 1]
             /\ own' \in (IF k = n /\ own THEN {FALSE, vm[k] > 1} ELSE {own})
             /\ UNCHANGED <<phase, n, op, req, retired, used, asked, told, wrong>>
Stop == /\ op # "idle" /\ op' = "idle"
        /\ UNCHANGED <<phase, n, req, vm, retired, used, asked, told, own, wrong>>

Next == Nessa \/ Stop \/ (\E k \in Keys : Land(k) \/ GetLost(k) \/ Vanish(k))
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in Listed \cup {"None", "Removed"} /\ n \in 0..Tries
          /\ op \in {"idle", "creating", "answered", "readying", "removing"}
          /\ req \in [Keys -> 0..Requests] /\ vm \in [Machines -> 0..Requests]
          /\ retired \subseteq Keys /\ used \subseteq Keys
          /\ asked \in BOOLEAN /\ told \in BOOLEAN /\ own \in BOOLEAN
NothingCostsUnseen == \A k \in Keys : vm[k] + req[k] > 0 =>
                        (k \in retired \/ (k = n /\ phase \in Listed))
UsedOnlyAfterSaved == phase = "Asking" => n \notin used
WorkGoesOnlyWhenAsked == wrong # "work deleted"
SameMachine == wrong # "another machine"
GoneIsTrue == wrong # "not gone"
GivenUpIsSaidFirst == n \in retired => phase \in {"Removing", "Removed", "Failed"}
OthersUntouched == vm[Stranger] = 1
GivenUpIsSwept == \A k \in retired : vm[k] > 0 => ENABLED (Nessa /\ vm'[k] < vm[k])
ExtraIsTold == (phase \in Keeping /\ vm[n] > 1 /\ ~told) => ENABLED (Nessa /\ told')
RemovingGoesOn ==
  phase = "Removing" =>
    CASE op # "removing" -> ENABLED (Nessa /\ op' = "removing")
      [] op = "removing" /\ n \notin retired -> ENABLED (Nessa /\ n \in retired')
      [] op = "removing" /\ n \in retired /\ vm[n] > 0 -> ENABLED (Nessa /\ vm'[n] < vm[n])
      [] OTHER -> ENABLED (Nessa /\ phase' # "Removing")
=============================================================================
