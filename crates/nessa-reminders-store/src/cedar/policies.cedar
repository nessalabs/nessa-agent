@id("reminders.the-person-themselves")
permit (
    principal is NessaReminders::Person,
    action == NessaReminders::Action::"use",
    resource is NessaReminders::Reminders
)
when { context.admittedAs == "owner" && resource.owner == principal };
