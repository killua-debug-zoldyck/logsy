//! Where the pages of the user guide are, which Help ▸ User guide opens in
//! the default browser.
//!
//! A package puts them in a `user-guide` folder beside `logsy.exe`. A build run
//! from the repository finds them in `docs/user-guide`, where they are
//! written, so that a developer sees the same pages.

use std::fmt;
use std::path::{Path, PathBuf};

/// The folder beside the program that holds the guide in a package.
pub(crate) const GUIDE_FOLDER: &str = "user-guide";

/// The first page of the guide, in that folder.
pub(crate) const GUIDE_START: &str = "index.html";

/// Where the guide is written, in the repository the program was built from.
const REPOSITORY_GUIDE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/user-guide");

/// The user guide could not be found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuideMissing {
    /// The first page looked for, beside the program if its place was known.
    pub(crate) looked_for: PathBuf,
}

impl fmt::Display for GuideMissing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "The user guide is not installed: there is no {}. Reinstall Logsy, or unpack the whole portable zip.",
            self.looked_for.display()
        )
    }
}

impl std::error::Error for GuideMissing {}

/// The first page of the guide for the program at `program`: beside it, or
/// else in the repository it was built from.
///
/// # Errors
///
/// [`GuideMissing`] if neither has the page.
pub(crate) fn find_user_guide(program: Option<&Path>) -> Result<PathBuf, GuideMissing> {
    let beside = program
        .and_then(Path::parent)
        .map(|folder| folder.join(GUIDE_FOLDER).join(GUIDE_START));
    let repository = Path::new(REPOSITORY_GUIDE).join(GUIDE_START);
    first_page(beside, repository)
}

/// `beside` if that page exists, else `repository` if that one does.
fn first_page(beside: Option<PathBuf>, repository: PathBuf) -> Result<PathBuf, GuideMissing> {
    let places = beside.iter().chain(std::iter::once(&repository));
    if let Some(found) = places.into_iter().find(|page| page.is_file()) {
        return Ok(found.clone());
    }
    Err(GuideMissing {
        looked_for: beside.unwrap_or(repository),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for one test, removed when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("logsy-user-guide-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap_or_else(|error| panic!("{error}"));
            Self(path)
        }

        fn page(&self, folder: &str) -> PathBuf {
            let page = self.0.join(folder).join(GUIDE_START);
            std::fs::create_dir_all(self.0.join(folder)).unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(&page, "<!DOCTYPE html>").unwrap_or_else(|e| panic!("{e}"));
            page
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_guide_beside_the_program_comes_first() {
        let folder = Folder::new("beside");
        let beside = folder.page(GUIDE_FOLDER);
        let repository = folder.page("docs");
        assert_eq!(first_page(Some(beside.clone()), repository), Ok(beside));
    }

    #[test]
    fn without_it_the_repository_has_the_guide() {
        let folder = Folder::new("repository");
        let repository = folder.page("docs");
        let beside = folder.0.join(GUIDE_FOLDER).join(GUIDE_START);
        assert_eq!(first_page(Some(beside), repository.clone()), Ok(repository));
    }

    #[test]
    fn with_neither_it_says_where_it_looked_beside_the_program() {
        let folder = Folder::new("neither");
        let beside = folder.0.join(GUIDE_FOLDER).join(GUIDE_START);
        let repository = folder.0.join("docs").join(GUIDE_START);
        let missing = first_page(Some(beside.clone()), repository);
        assert_eq!(missing, Err(GuideMissing { looked_for: beside }));
    }
}
