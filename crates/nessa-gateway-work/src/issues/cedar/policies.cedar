@id("issue-trackers.person-actions")
permit (
    principal is NessaIssueTrackers::Caller,
    action in [
        NessaIssueTrackers::Action::"closeSlot",
        NessaIssueTrackers::Action::"checkProvider",
        NessaIssueTrackers::Action::"closeProviderIssue"
    ],
    resource is NessaIssueTrackers::Tracker
)
when {
    principal.admittedAs == "owner" ||
    principal.admittedAs == "grant"
};
