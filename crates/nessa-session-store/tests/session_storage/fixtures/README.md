# Storage input fixtures

`retired-opening.bin` is a fixed **handcrafted** retired-shape opening frame,
not bytes captured from a historical producer. The public record test creates
its stream with the actual current producer, substitutes this row through
SQLite, checks repeated typed corruption without mutation, then restores and
accepts the original current data. Exact historical-emission provenance remains
OPEN. No compatibility reader or fixture encoder is added.

`saved_before_the_records_crate.sql` is a **recorded** database: the text dump
of `records.sqlite3` after the store of commit 21c2061d saved one session to it.
The session has two finished saves and a third that was refused after its first
unit. Do not regenerate it while `StorageError::SCHEMA_VERSION` is 5: it stands for the
files people already have. When that version changes, no build reads them, and
this file goes with RECORDS-008.
