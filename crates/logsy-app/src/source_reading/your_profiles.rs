//! "Your profiles": the profiles of this session that are not built in,
//! loaded from a file, saved from the editor or brought back by a
//! workspace. They are not kept between runs (decision sheet: the library
//! is later); a workspace keeps those its sources are read with.

use std::path::PathBuf;

use logsy_parser::{ParserProfile, ProfileLimits};

/// Most profiles of the list. The oldest one goes when another comes.
/// **Provisional**: the maintainer must confirm it.
pub const MAX_YOUR_PROFILES: usize = 32;

/// One profile that is not built in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YourProfile {
    /// Its name, as its text says.
    pub name: String,
    /// Its text, as loaded or saved.
    pub text: String,
    /// The file it was loaded from or saved to, if any.
    pub file: Option<PathBuf>,
}

impl YourProfile {
    /// The profile of `text`, named as the text says or "Saved profile" if
    /// the name cannot be read.
    pub fn of_text(text: &str, file: Option<PathBuf>) -> Self {
        let name = ParserProfile::name_of(text, &ProfileLimits::default());
        Self {
            name: name.unwrap_or_else(|| "Saved profile".to_owned()),
            text: text.to_owned(),
            file,
        }
    }

    /// Whether it is the profile of `text`, whatever its line endings.
    pub fn has_text(&self, text: &str) -> bool {
        same_text(&self.text, text)
    }
}

/// Whether two profile texts are the same but for their line endings, as a
/// checkout or a saved investigation can change them.
fn same_text(one: &str, other: &str) -> bool {
    one.replace('\r', "") == other.replace('\r', "")
}

/// The list, oldest first.
#[derive(Clone, Debug, Default)]
pub struct YourProfiles {
    list: Vec<YourProfile>,
}

impl YourProfiles {
    /// The profiles, oldest first.
    pub fn all(&self) -> &[YourProfile] {
        &self.list
    }

    /// Adds `profile`, or puts it in place of the one with the same text,
    /// keeping the file it is known by. The oldest goes if the list is full.
    pub fn add(&mut self, profile: YourProfile) {
        if let Some(known) = self.list.iter_mut().find(|one| one.has_text(&profile.text)) {
            let file = profile.file.or_else(|| known.file.take());
            *known = YourProfile { file, ..profile };
            return;
        }
        if self.list.len() >= MAX_YOUR_PROFILES {
            self.list.remove(0);
        }
        self.list.push(profile);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str) -> YourProfile {
        YourProfile::of_text(&format!("schema_version = 1\nname = \"{name}\"\n"), None)
    }

    #[test]
    fn a_profile_is_added_once_whatever_its_line_endings() {
        let mut list = YourProfiles::default();
        let mine = profile("Mine");
        list.add(mine.clone());
        let crlf = YourProfile {
            text: mine.text.replace('\n', "\r\n"),
            file: Some(PathBuf::from("mine.toml")),
            ..mine.clone()
        };
        list.add(crlf);
        assert_eq!(list.all().len(), 1);
        assert_eq!(list.all()[0].file, Some(PathBuf::from("mine.toml")));
        // Seen again without a file, it keeps the one it is known by.
        list.add(mine);
        assert_eq!(list.all()[0].file, Some(PathBuf::from("mine.toml")));
    }

    #[test]
    fn the_list_is_bounded_and_the_oldest_goes() {
        let mut list = YourProfiles::default();
        for n in 0..=MAX_YOUR_PROFILES {
            list.add(profile(&format!("p{n}")));
        }
        assert_eq!(list.all().len(), MAX_YOUR_PROFILES);
        assert_eq!(list.all()[0].name, "p1");
        assert_eq!(
            list.all()[MAX_YOUR_PROFILES - 1].name,
            format!("p{MAX_YOUR_PROFILES}")
        );
    }

    #[test]
    fn a_text_without_a_readable_name_is_a_saved_profile() {
        assert_eq!(YourProfile::of_text("not toml", None).name, "Saved profile");
    }
}
