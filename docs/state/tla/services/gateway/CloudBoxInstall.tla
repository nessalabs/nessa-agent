--------------------------- MODULE CloudBoxInstall ---------------------------
\* A new Cloud Box installs the gateway's own release on its first start:
\* the gateway reads the release's host manifest, checks its signature and
\* version, and hands the VM one URL and sha256; the VM downloads, checks the
\* bytes, unpacks beside the old tree and switches only a complete one in.
\* The network may answer a forged manifest or tampered bytes, the VM may
\* crash mid-unpack, and any step may fail, which removes the VM.
EXTENDS Naturals
VARIABLES manifest, checked, sha, download, tree, running, vm, outcome
vars == <<manifest, checked, sha, download, tree, running, vm, outcome>>
Sources == {"none", "genuine", "forged"}
Bytes == {"none", "genuine", "tampered"}
Trees == {"none", "partial", "genuine", "tampered"}
Init == manifest = "none" /\ checked = FALSE /\ sha = "none" /\ download = "none"
  /\ tree = "none" /\ running = FALSE /\ vm = "made" /\ outcome = "pending"
Open == outcome = "pending" /\ vm = "made"
Fetch == Open /\ manifest = "none" /\ manifest' \in {"genuine", "forged"}
  /\ UNCHANGED <<checked, sha, download, tree, running, vm, outcome>>
Check == Open /\ manifest = "genuine" /\ ~checked /\ checked' = TRUE
  /\ UNCHANGED <<manifest, sha, download, tree, running, vm, outcome>>
Hand == Open /\ checked /\ sha = "none" /\ sha' = manifest
  /\ UNCHANGED <<manifest, checked, download, tree, running, vm, outcome>>
Download == Open /\ sha /= "none" /\ download = "none" /\ download' \in {"genuine", "tampered"}
  /\ UNCHANGED <<manifest, checked, sha, tree, running, vm, outcome>>
Unpack == Open /\ download /= "none" /\ download = sha /\ tree \in {"none", "partial"}
  /\ tree' = "partial"
  /\ UNCHANGED <<manifest, checked, sha, download, running, vm, outcome>>
Switch == Open /\ tree = "partial" /\ tree' = download
  /\ UNCHANGED <<manifest, checked, sha, download, running, vm, outcome>>
Start == Open /\ tree = "genuine" /\ ~running /\ running' = TRUE
  /\ UNCHANGED <<manifest, checked, sha, download, tree, vm, outcome>>
Enroll == Open /\ running /\ outcome' = "enrolled"
  /\ UNCHANGED <<manifest, checked, sha, download, tree, running, vm>>
Fail == Open /\ ~running /\ outcome' = "failed" /\ vm' = "removed"
  /\ UNCHANGED <<manifest, checked, sha, download, tree, running>>
Next == Fetch \/ Check \/ Hand \/ Download \/ Unpack \/ Switch \/ Start \/ Enroll \/ Fail
Spec == Init /\ [][Next]_vars
TypeOK == manifest \in Sources /\ checked \in BOOLEAN /\ sha \in Sources
  /\ download \in Bytes /\ tree \in Trees /\ running \in BOOLEAN
  /\ vm \in {"made", "removed"} /\ outcome \in {"pending", "enrolled", "failed"}
OnlyCheckedShaHanded == sha /= "none" => (checked /\ sha = "genuine")
InstalledOnlyGenuine == tree \in {"none", "partial", "genuine"}
RunsOnlyCompleteGenuine == running => tree = "genuine"
EnrolledRuns == outcome = "enrolled" => running
FailedLeavesNoVm == outcome = "failed" => vm = "removed"
=============================================================================
