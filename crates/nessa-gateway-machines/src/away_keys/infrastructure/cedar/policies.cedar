@id("away-key.own-thread-on-its-own-machine")
permit (
    principal is NessaAwayKey::Person,
    action == NessaAwayKey::Action::"use",
    resource is NessaAwayKey::Key
)
when { context.machineMadeForThread && resource.owner == principal };
