--------------------------- MODULE RetiredAgentData ---------------------------
(* What a gateway keeps for an agent the active registry no longer lists:      *)
(* account rows and folders, a sign-in in progress, and a deletion that still  *)
(* owes the agent's own copy. Swaps happen while serving (hot reload) or       *)
(* between runs (an update); a restart reads whatever revision is active. A    *)
(* sign-in's last step runs under the catalog read guard, so it sees the       *)
(* snapshot current at that moment and no publish lands inside it.           *)
EXTENDS Naturals

CONSTANTS A, B, NoAgent

TolerantStart == TRUE        \* FALSE: start refuses to serve when an account row names an unlisted agent
KeepRetiredRows == TRUE      \* FALSE: the start sweep deletes an unlisted agent's account rows and folders
KeepRetiredFolders == TRUE   \* FALSE: the start sweep treats an unlisted agent's account folder as an orphan
SignInChecksRegistry == TRUE \* FALSE: a sign-in that began while the agent was listed adds its account without asking again
OweErasure == TRUE           \* FALSE: deleting an unlisted agent's conversation is final without its copy erased

Agents == {A, B}
MaxSwaps == 2
MaxRestarts == 1

VARIABLES present, gw, acct, folder, signing, rec, del, erased, swaps, restarts, acctOnUnlisted, slips

vars == <<present, gw, acct, folder, signing, rec, del, erased, swaps, restarts, acctOnUnlisted, slips>>

TypeOK ==
  /\ present \in [Agents -> BOOLEAN]
  /\ gw \in {"Serving", "Starting", "Failed"}
  /\ acct \in [Agents -> BOOLEAN]
  /\ folder \in [Agents -> BOOLEAN]
  /\ signing \in [Agents -> BOOLEAN]
  /\ rec \in Agents \cup {NoAgent}
  /\ del \in {"None", "Owed", "Final"}
  /\ erased \in BOOLEAN
  /\ swaps \in 0..MaxSwaps
  /\ restarts \in 0..MaxRestarts
  /\ acctOnUnlisted \in BOOLEAN

Track ==
  slips' = slips \cup (IF gw = "Starting" => acct' = acct THEN {} ELSE {"rows"})


Init ==
  /\ slips = {}
  /\ present = [x \in Agents |-> TRUE]
  /\ gw = "Serving"
  /\ acct = [x \in Agents |-> FALSE]
  /\ folder = [x \in Agents |-> FALSE]
  /\ signing = [x \in Agents |-> FALSE]
  /\ rec = NoAgent
  /\ del = "None"
  /\ erased = FALSE
  /\ swaps = 0
  /\ restarts = 0
  /\ acctOnUnlisted = FALSE

SignInBegin(x) ==
  /\ gw = "Serving" /\ present[x] /\ ~acct[x] /\ ~signing[x]
  /\ signing' = [signing EXCEPT ![x] = TRUE]
  /\ UNCHANGED <<present, gw, acct, folder, rec, del, erased, swaps, restarts, acctOnUnlisted>>
  /\ Track

SignInFinish(x) ==
  /\ gw = "Serving" /\ signing[x]
  /\ SignInChecksRegistry => present[x]
  /\ signing' = [signing EXCEPT ![x] = FALSE]
  /\ acct' = [acct EXCEPT ![x] = TRUE]
  /\ folder' = [folder EXCEPT ![x] = TRUE]
  /\ acctOnUnlisted' = (acctOnUnlisted \/ ~present[x])
  /\ UNCHANGED <<present, gw, rec, del, erased, swaps, restarts>>
  /\ Track

SignInRefused(x) ==
  /\ gw = "Serving" /\ signing[x] /\ ~present[x]
  /\ signing' = [signing EXCEPT ![x] = FALSE]
  /\ UNCHANGED <<present, gw, acct, folder, rec, del, erased, swaps, restarts, acctOnUnlisted>>
  /\ Track

CreateConversation(x) ==
  /\ gw = "Serving" /\ present[x] /\ rec = NoAgent
  /\ rec' = x
  /\ UNCHANGED <<present, gw, acct, folder, signing, del, erased, swaps, restarts, acctOnUnlisted>>
  /\ Track

Delete ==
  /\ gw = "Serving" /\ rec \in Agents /\ del = "None"
  /\ IF present[rec]
       THEN del' = "Final" /\ erased' = TRUE
       ELSE /\ del' = (IF OweErasure THEN "Owed" ELSE "Final")
            /\ UNCHANGED erased
  /\ UNCHANGED <<present, gw, acct, folder, signing, rec, swaps, restarts, acctOnUnlisted>>
  /\ Track

EraseOwed ==
  /\ gw = "Serving" /\ del = "Owed" /\ present[rec]
  /\ del' = "Final" /\ erased' = TRUE
  /\ UNCHANGED <<present, gw, acct, folder, signing, rec, swaps, restarts, acctOnUnlisted>>
  /\ Track

Swap(x) ==
  /\ swaps < MaxSwaps /\ gw # "Failed"
  /\ present' = [present EXCEPT ![x] = ~@]
  /\ swaps' = swaps + 1
  /\ UNCHANGED <<gw, acct, folder, signing, rec, del, erased, restarts, acctOnUnlisted>>
  /\ Track

Restart ==
  /\ gw \in {"Serving", "Failed"} /\ restarts < MaxRestarts
  /\ gw' = "Starting" /\ restarts' = restarts + 1
  /\ signing' = [x \in Agents |-> FALSE]
  /\ UNCHANGED <<present, acct, folder, rec, del, erased, swaps, acctOnUnlisted>>
  /\ Track

Start ==
  /\ gw = "Starting"
  /\ gw' = IF ~TolerantStart /\ \E x \in Agents : acct[x] /\ ~present[x]
             THEN "Failed" ELSE "Serving"
  /\ acct' = [x \in Agents |-> IF ~KeepRetiredRows /\ ~present[x] THEN FALSE ELSE acct[x]]
  /\ folder' = [x \in Agents |->
                  IF (~KeepRetiredFolders \/ ~KeepRetiredRows) /\ ~present[x] THEN FALSE ELSE folder[x] /\ acct[x]]
  /\ UNCHANGED <<present, signing, rec, del, erased, swaps, restarts, acctOnUnlisted>>
  /\ Track

Next ==
  \/ \E x \in Agents : SignInBegin(x) \/ SignInFinish(x) \/ SignInRefused(x) \/ CreateConversation(x) \/ Swap(x)
  \/ Delete \/ EraseOwed \/ Restart \/ Start

Spec == Init /\ [][Next]_vars

StartupNeverFails == gw # "Failed"
RetiredAccountKept == \A x \in Agents : acct[x] => folder[x]
NoAccountForUnlisted == ~acctOnUnlisted
FinalMeansErased == del = "Final" => erased
RowsSurviveStart == "rows" \notin slips
=============================================================================
