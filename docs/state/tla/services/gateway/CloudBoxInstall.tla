--------------------------- MODULE CloudBoxInstall ---------------------------
\* A new Cloud Box installs the gateway's own release on its first start:
\* the gateway reads the release's host manifest, checks its signature and
\* version, and hands the VM one URL and sha256; the VM downloads, checks the
\* bytes, unpacks beside the old tree and switches only a complete one in.
\* The network may answer a forged manifest or tampered bytes, the VM may
\* crash mid-unpack, and any step may fail. The VM stays then, and its box
\* stays on the list, until somebody tries again or removes it.
EXTENDS Naturals
VARIABLES manifest, checked, sha, download, tree, running, vm, listed, outcome
vars == <<manifest, checked, sha, download, tree, running, vm, listed, outcome>>
Sources == {"none", "genuine", "forged"}
Bytes == {"none", "genuine", "tampered"}
Trees == {"none", "partial", "genuine", "tampered"}
Init == manifest = "none" /\ checked = FALSE /\ sha = "none" /\ download = "none"
  /\ tree = "none" /\ running = FALSE /\ vm = "made" /\ listed = TRUE /\ outcome = "pending"
Open == outcome = "pending" /\ vm = "made"
Fetch == Open /\ manifest = "none" /\ manifest' \in {"genuine", "forged"}
  /\ UNCHANGED <<checked, sha, download, tree, running, vm, listed, outcome>>
Check == Open /\ manifest = "genuine" /\ ~checked /\ checked' = TRUE
  /\ UNCHANGED <<manifest, sha, download, tree, running, vm, listed, outcome>>
Hand == Open /\ checked /\ sha = "none" /\ sha' = manifest
  /\ UNCHANGED <<manifest, checked, download, tree, running, vm, listed, outcome>>
Download == Open /\ sha /= "none" /\ download = "none" /\ download' \in {"genuine", "tampered"}
  /\ UNCHANGED <<manifest, checked, sha, tree, running, vm, listed, outcome>>
Unpack == Open /\ download /= "none" /\ download = sha /\ tree \in {"none", "partial"}
  /\ tree' = "partial"
  /\ UNCHANGED <<manifest, checked, sha, download, running, vm, listed, outcome>>
Switch == Open /\ tree = "partial" /\ tree' = download
  /\ UNCHANGED <<manifest, checked, sha, download, running, vm, listed, outcome>>
Start == Open /\ tree = "genuine" /\ ~running /\ running' = TRUE
  /\ UNCHANGED <<manifest, checked, sha, download, tree, vm, listed, outcome>>
Enroll == Open /\ running /\ outcome' = "enrolled"
  /\ UNCHANGED <<manifest, checked, sha, download, tree, running, vm, listed>>
Fail == Open /\ outcome' = "failed"
  /\ UNCHANGED <<manifest, checked, sha, download, tree, running, vm, listed>>
TryAgain == outcome = "failed" /\ vm = "made" /\ outcome' = "pending"
  /\ manifest' = "none" /\ checked' = FALSE /\ sha' = "none" /\ download' = "none"
  /\ tree' = (IF tree = "partial" THEN "none" ELSE tree)
  /\ UNCHANGED <<running, vm, listed>>
Remove == outcome = "failed" /\ vm = "made" /\ vm' = "removed" /\ listed' = FALSE
  /\ running' = FALSE
  /\ UNCHANGED <<manifest, checked, sha, download, tree, outcome>>
Next == Fetch \/ Check \/ Hand \/ Download \/ Unpack \/ Switch \/ Start \/ Enroll \/ Fail
  \/ TryAgain \/ Remove
Spec == Init /\ [][Next]_vars
TypeOK == manifest \in Sources /\ checked \in BOOLEAN /\ sha \in Sources
  /\ download \in Bytes /\ tree \in Trees /\ running \in BOOLEAN
  /\ vm \in {"made", "removed"} /\ listed \in BOOLEAN /\ outcome \in {"pending", "enrolled", "failed"}
OnlyCheckedShaHanded == sha /= "none" => (checked /\ sha = "genuine")
InstalledOnlyGenuine == tree \in {"none", "partial", "genuine"}
RunsOnlyCompleteGenuine == running => tree = "genuine"
EnrolledRuns == outcome = "enrolled" => running
MadeIsListed == vm = "made" => listed
=============================================================================
