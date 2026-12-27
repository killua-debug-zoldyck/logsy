/// Evaluates a licence expression: `OR` needs one side, `AND` both and binds
/// tighter, parentheses group, and `A/B` is the old spelling of `A OR B`.
///
/// `A WITH B` is a licence of its own, so it must be on the list in full: an
/// exception changes the terms, and only a person can say whether that
/// matters. Unknown licences are simply not allowed.
///
/// # Errors
///
/// Returns why the expression is not understood.
pub(crate) fn is_satisfied(
    expression: &str,
    is_allowed: &dyn Fn(&str) -> bool,
) -> Result<bool, String> {
    let spaced = expression
        .replace('/', " OR ")
        .replace('(', " ( ")
        .replace(')', " ) ");
    let mut parser = Parser {
        words: spaced.split_whitespace().collect(),
        position: 0,
        depth: 0,
        is_allowed,
    };
    let satisfied = parser.any_of()?;
    match parser.peek() {
        None => Ok(satisfied),
        Some(word) => Err(format!("unexpected {word:?}")),
    }
}

/// Real expressions nest once or twice; the limit protects the stack.
const MAX_DEPTH: usize = 16;

struct Parser<'a> {
    words: Vec<&'a str>,
    position: usize,
    depth: usize,
    is_allowed: &'a dyn Fn(&str) -> bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.words.get(self.position).copied()
    }

    fn take(&mut self, word: &str) -> bool {
        let found = self.peek() == Some(word);
        self.position += usize::from(found);
        found
    }

    fn any_of(&mut self) -> Result<bool, String> {
        let mut satisfied = self.all_of()?;
        while self.take("OR") {
            satisfied |= self.all_of()?;
        }
        Ok(satisfied)
    }

    fn all_of(&mut self) -> Result<bool, String> {
        let mut satisfied = self.term()?;
        while self.take("AND") {
            satisfied &= self.term()?;
        }
        Ok(satisfied)
    }

    fn term(&mut self) -> Result<bool, String> {
        if self.take("(") {
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return Err(format!("more than {MAX_DEPTH} nested parentheses"));
            }
            let satisfied = self.any_of()?;
            if !self.take(")") {
                return Err("a missing `)`".to_owned());
            }
            self.depth -= 1;
            return Ok(satisfied);
        }
        let licence = self.identifier()?;
        if self.take("WITH") {
            let exception = self.identifier()?;
            return Ok((self.is_allowed)(&format!("{licence} WITH {exception}")));
        }
        Ok((self.is_allowed)(licence))
    }

    fn identifier(&mut self) -> Result<&'a str, String> {
        let word = self
            .peek()
            .ok_or_else(|| "it ends where a licence is expected".to_owned())?;
        if matches!(word, "OR" | "AND" | "WITH" | "(" | ")") {
            return Err(format!("{word:?} where a licence is expected"));
        }
        self.position += 1;
        Ok(word)
    }
}
