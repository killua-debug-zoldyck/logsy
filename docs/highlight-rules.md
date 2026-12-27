# Logsy — Highlight Rules

**Status:** Schema version 1, implemented in `logsy-search` (which parts of a line stand out) and `logsy-workspace` (the saved rules). The colours of the styles are design tokens ([DESIGN.md](../DESIGN.md#highlight-tokens)). The log view draws them, and the Highlights dialog edits them for the time Logsy runs; importing, exporting and saving them from the screen is still to come. The decision record is [ADR 0020](decisions.md).

Highlight rules make parts of a line stand out while it is read or followed live. They never hide a line and never change what a search finds. A set of rules is a small TOML file that can be read, edited and sent to a colleague.

## Example

```toml
schema_version = 1
name = "Payments"

[[rule]]
literal = "timeout"
ignore_case = true
whole_word = true
style = "critical"

[[rule]]
regex = 'took \d{4,}ms'
ignore_case = false
style = "important"
```

## Precedence

The order of the rules is their priority: **the earlier rule wins**. Where matches of several rules overlap, each character belongs to the first rule that matches it, and a later rule keeps what is left of its match, on one side or both. With the rules `cd` and then `abcdef`, the text `abcdef` shows `ab` by the second rule, `cd` by the first and `ef` by the second.

Only the start of a very long line is examined (64 KiB by default). The result then says that it is partial.

## Keys

| Key | Required | Meaning |
|---|---|---|
| `schema_version` | Yes | `1`. It is checked first. A file with a newer version is refused with a request to update Logsy |
| `name` | Yes | 1 to 128 characters, without control characters or surrounding spaces |
| `[[rule]]` | At least one, at most 64 | A rule, the most important first |

Each rule holds one pattern, written as in a [search profile](search-profiles.md#keys) (`literal` with `ignore_case` and `whole_word`, or `regex` with `ignore_case`), and:

| Key | Required | Meaning |
|---|---|---|
| `style` | Yes | One of the styles below |

## Styles

A style is a name, never a colour. Each has a second sign, so that nobody has to tell colours apart.

| Style | Meaning | Sign besides colour |
|---|---|---|
| `critical` | Needs attention now | Double underline |
| `important` | Should be looked at | Solid underline |
| `notice` | Worth noticing | Dotted underline |
| `positive` | Something went well | Dashed underline |
| `muted` | Expected noise | Italic |

Their colours are the highlight tokens in [DESIGN.md](../DESIGN.md#highlight-tokens), with their contrast.

## Validation

A set is validated when it is made, imported and loaded from a workspace:

- at most 64 rules and a text of at most 64 KiB;
- every pattern compiles as in a live search, within the **user's** regex limits, which are not in the file;
- unknown keys and unknown styles are errors. The first problem is reported with its key, line and column.
