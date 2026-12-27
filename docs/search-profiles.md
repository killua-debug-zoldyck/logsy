# Logsy — Search Profiles

**Status:** Schema version 1, implemented in `logsy-workspace`. The window builds each search as a profile, but the form, the import and export dialogs and the list of saved searches are still to come. The decision record is [ADR 0013](decisions.md).

A search profile is a named, reusable search: what to find, what to leave out, and with which options. It is a small TOML file that can be read, edited, put under version control or sent to a colleague. Importing, validating and exporting never use a network.

## Example

```toml
schema_version = 1
name = "Slow payments"

[[include]]
literal = "PaymentTimeout"
ignore_case = false
whole_word = true

[[include]]
regex = 'took \d{4,}ms'
ignore_case = false

[[exclude]]
literal = "heartbeat"
ignore_case = true
whole_word = false
```

A line is a result when at least one `[[include]]` pattern matches it and no `[[exclude]]` pattern does: exclusion wins, as in every Logsy search.

## Keys

| Key | Required | Meaning |
|---|---|---|
| `schema_version` | Yes | `1`. It is checked first. A file with a newer version is refused with a request to update Logsy |
| `name` | Yes | 1 to 128 characters, without control characters or surrounding spaces |
| `[[include]]` | At least one | A pattern to find |
| `[[exclude]]` | No | A pattern that removes a line from the results |

Each pattern table holds exactly one of:

| Key | Options | Meaning |
|---|---|---|
| `literal` | `ignore_case`, `whole_word` | Exact text |
| `regex` | `ignore_case` | A regular expression in the `regex` crate's syntax. Write `\b` for whole words |

An option that is left out is `false`. Logsy writes every option, so an exported file says everything it does.

In TOML, a single-quoted string (`'took \d+ms'`) keeps backslashes as they are, which is the easiest way to write a regular expression by hand. Logsy writes double-quoted strings, in which each backslash is doubled; both mean the same.

## Validation

A profile is compiled exactly as a live search is, so a profile that imports can run:

- at most 32 include and exclude patterns together, and a text of at most 64 KiB;
- no empty pattern, and none that needs a line break (a search matches within one line);
- every regular expression within the **user's** regex limits. The limits are deliberately not in the file: a profile from someone else cannot raise them.

Unknown keys are errors, so a typo cannot silently change what a search finds. The first problem is reported with its key, line and column, for example:

```text
line 9, column 1: `include[1].ignroe_case`: unknown key; the keys allowed here are: regex, ignore_case
```

A profile saved in a workspace is stored as this text and validated again when it is loaded.
