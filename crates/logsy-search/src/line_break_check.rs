use regex_syntax::ast::{Ast, ClassSet, ClassSetItem};

/// Whether a regex, as written, asks for a line terminator: a literal LF or
/// CR (`\n`, `\r`, `\x0A`, `\u{000D}`, a typed line break) outside a negated
/// class, including one inside a class (`[\r\n]`) or as a range endpoint.
///
/// Search matches within one line, terminator excluded, so such a pattern
/// could only fail silently where it needs the terminator; it is rejected
/// instead. Patterns that merely can match LF among other characters (`\s`,
/// `.` with `(?s)`, `[^x]`, `[\x00-\x7F]`) or exclude it (`[^\n]`) match
/// within lines and are allowed. The syntax tree is inspected rather than
/// the compiled form because compilation merges `\n|x` into one class.
pub(crate) fn needs_line_terminator(ast: &Ast) -> bool {
    match ast {
        Ast::Literal(literal) => is_terminator(literal.c),
        Ast::ClassBracketed(class) => !class.negated && set_names_terminator(&class.kind),
        Ast::Repetition(repetition) => needs_line_terminator(&repetition.ast),
        Ast::Group(group) => needs_line_terminator(&group.ast),
        Ast::Alternation(alternation) => alternation.asts.iter().any(needs_line_terminator),
        Ast::Concat(concat) => concat.asts.iter().any(needs_line_terminator),
        Ast::Empty(_)
        | Ast::Flags(_)
        | Ast::Dot(_)
        | Ast::Assertion(_)
        | Ast::ClassUnicode(_)
        | Ast::ClassPerl(_) => false,
    }
}

fn set_names_terminator(set: &ClassSet) -> bool {
    match set {
        ClassSet::Item(item) => item_names_terminator(item),
        ClassSet::BinaryOp(operation) => {
            set_names_terminator(&operation.lhs) || set_names_terminator(&operation.rhs)
        }
    }
}

fn item_names_terminator(item: &ClassSetItem) -> bool {
    match item {
        ClassSetItem::Literal(literal) => is_terminator(literal.c),
        ClassSetItem::Range(range) => is_terminator(range.start.c) || is_terminator(range.end.c),
        ClassSetItem::Bracketed(class) => !class.negated && set_names_terminator(&class.kind),
        ClassSetItem::Union(union) => union.items.iter().any(item_names_terminator),
        ClassSetItem::Empty(_)
        | ClassSetItem::Ascii(_)
        | ClassSetItem::Unicode(_)
        | ClassSetItem::Perl(_) => false,
    }
}

fn is_terminator(character: char) -> bool {
    character == '\n' || character == '\r'
}
