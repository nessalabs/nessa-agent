@id("guest_bridge.linker")
permit (
    principal is NessaLink::Person,
    action == NessaLink::Action::"use",
    resource is NessaLink::Link
)
when { resource.linkedBy == principal };
