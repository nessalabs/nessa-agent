# Storage input fixtures

`retired-opening.bin` is a fixed **handcrafted** retired-shape opening frame,
not bytes captured from a historical producer. The public record test creates
its stream with the actual current producer, substitutes this row through
SQLite, checks repeated typed corruption without mutation, then restores and
accepts the original current data. Exact historical-emission provenance remains
OPEN. No compatibility reader or fixture encoder is added.

`saved_at_record_version_5.sql` is a **recorded** database: the text dump of
`records.sqlite3` after the store of commit 4e5b5a93 saved one session to it.
The session has two finished saves, one with a finished turn, and a third that
was refused after its first unit. Do not regenerate it: it stands for the chats
people have at record version 5.
