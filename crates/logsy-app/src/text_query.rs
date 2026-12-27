//! A text query typed in a search box, as a search profile: the timeline's
//! text filter, which is saved, and the query of a chart.

use logsy_search::RegexLimits;
use logsy_workspace::SearchProfile;

use crate::SearchInput;

/// The profile named `name` that finds `input`. It compiles the pattern, so
/// call it on a worker.
///
/// # Errors
///
/// Returns why the pattern cannot be used.
pub(crate) fn text_query(
    name: &str,
    input: &SearchInput,
    limits: &RegexLimits,
) -> Result<SearchProfile, String> {
    SearchProfile::new(name, vec![input.pattern()], Vec::new(), limits)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use logsy_search::CaseSensitivity;

    use super::*;

    fn filter(input: &SearchInput) -> SearchProfile {
        let limits = RegexLimits::default();
        let profile = text_query("timeline", input, &limits).unwrap_or_else(|why| panic!("{why}"));
        // As it comes back from a saved investigation.
        SearchProfile::parse(&profile.to_text(), &limits).unwrap_or_else(|why| panic!("{why}"))
    }

    fn input(text: &str, is_regex: bool, case: CaseSensitivity) -> SearchInput {
        SearchInput {
            text: text.to_owned(),
            is_regex,
            case,
            whole_word: false,
        }
    }

    #[test]
    fn plain_text_and_a_regex_each_keep_their_case_rule() {
        let plain = filter(&input("a.c", false, CaseSensitivity::Sensitive));
        assert!(plain.query().is_match("xa.cx"));
        assert!(!plain.query().is_match("abc"));
        assert!(!plain.query().is_match("A.C"));
        let regex = filter(&input("a.c", true, CaseSensitivity::Insensitive));
        assert!(regex.query().is_match("ABC"));
    }

    #[test]
    fn a_pattern_that_does_not_compile_is_refused_with_its_reason() {
        let limits = RegexLimits::default();
        let refused = text_query(
            "timeline",
            &input("(", true, CaseSensitivity::Sensitive),
            &limits,
        );
        assert!(refused.is_err_and(|why| why.contains("regex")));
    }
}
