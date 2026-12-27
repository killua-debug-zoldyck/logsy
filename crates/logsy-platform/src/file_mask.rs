use crate::WalkError;

/// A file-name pattern such as `*.log` or `app?.txt`: `*` matches any run of
/// characters, `?` exactly one, and everything else itself, ignoring case as
/// Windows file names do (each character compared by its single-character
/// uppercase form). A mask matches a name, never a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMask {
    pattern: Vec<char>,
}

impl FileMask {
    /// Parses `pattern`.
    ///
    /// # Errors
    ///
    /// Returns [`WalkError::InvalidMask`] for an empty pattern or one that
    /// contains a path separator.
    pub fn new(pattern: &str) -> Result<Self, WalkError> {
        let reason = if pattern.is_empty() {
            Some("it is empty")
        } else if pattern.contains(['\\', '/']) {
            Some("it contains a path separator; a mask matches file names only")
        } else {
            None
        };
        if let Some(reason) = reason {
            return Err(WalkError::InvalidMask {
                mask: pattern.to_owned(),
                reason,
            });
        }
        Ok(Self {
            pattern: pattern.chars().map(fold).collect(),
        })
    }

    /// Whether `name` matches the mask.
    pub fn matches(&self, name: &str) -> bool {
        let name: Vec<char> = name.chars().map(fold).collect();
        // Iterative wildcard matching: on a mismatch, retry from the last `*`
        // with one more character consumed. At most pattern × name steps.
        let (mut p, mut n) = (0, 0);
        let mut retry: Option<(usize, usize)> = None;
        while n < name.len() {
            match self.pattern.get(p) {
                Some('*') => {
                    retry = Some((p, n));
                    p += 1;
                }
                Some(&wanted) if wanted == '?' || wanted == name[n] => {
                    p += 1;
                    n += 1;
                }
                _ => match retry {
                    Some((star, consumed)) => {
                        p = star + 1;
                        n = consumed + 1;
                        retry = Some((star, consumed + 1));
                    }
                    None => return false,
                },
            }
        }
        self.pattern[p..].iter().all(|rest| *rest == '*')
    }
}

/// A character's uppercase form where Unicode maps it to one character; the
/// character itself otherwise.
fn fold(character: char) -> char {
    let mut upper = character.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(single), None) => single,
        _ => character,
    }
}
