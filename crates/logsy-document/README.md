# logsy-document

Strict, versioned TOML documents: the rules every TOML file Logsy reads follows ([ADR 0003](../../docs/decisions.md), [ADR 0011](../../docs/decisions.md)). Used by parser profiles (`logsy-parser`) and `settings.toml` (`logsy-platform`).

- `read_document` bounds the size, parses, checks `schema_version` first, and hands the root `Section` to the caller. `read_versioned_document` does the same for a range of versions and tells the caller which one the document has (`settings.toml` reads versions 1 and 2).
- `Section` gives typed, located access to keys and refuses unknown ones.
- `DocumentError` names the key's path, its line and column, and the fix.
- `DocumentWriter` writes documents that read back the same.

It uses the `toml` crate for parsing only, without `serde`, and depends on no other Logsy crate.
