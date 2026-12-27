use std::fmt;

use crate::licence_expression::is_satisfied;
use crate::packages::Usage;
use crate::{LicencePolicy, Packages};

/// A compiled package that the policy does not allow.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Violation {
    /// No way to satisfy the licence with the allowed ones.
    NotAllowed {
        /// Name and version of the package.
        package: String,
        /// The declared licence expression.
        licence: String,
    },
    /// The licence expression cannot be read, so nothing is known about it.
    NotUnderstood {
        /// Name and version of the package.
        package: String,
        /// The declared licence expression.
        licence: String,
        /// What is wrong with it.
        reason: String,
    },
    /// The package declares no licence expression.
    NotDeclared {
        /// Name and version of the package.
        package: String,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAllowed { package, licence } => write!(
                formatter,
                "{package} has the licence {licence:?}, which the policy does not allow; \
                 an exception needs the maintainer's approval"
            ),
            Self::NotUnderstood {
                package,
                licence,
                reason,
            } => write!(
                formatter,
                "the licence {licence:?} of {package} is not understood: {reason}"
            ),
            Self::NotDeclared { package } => {
                write!(formatter, "{package} declares no licence")
            }
        }
    }
}

/// Checks every package that is compiled for Windows x64, build scripts,
/// procedural macros, tests and tools included, in order of their names.
/// Packages that are only locked are never compiled, so they cannot fail.
pub fn find_violations(packages: &Packages, policy: &LicencePolicy) -> Vec<Violation> {
    packages
        .iter()
        .filter(|package| package.usage != Usage::NotCompiled)
        .filter_map(|package| {
            let Some(licence) = &package.licence else {
                return Some(Violation::NotDeclared {
                    package: package.to_string(),
                });
            };
            match is_satisfied(licence, &|id| policy.allows(&package.name, id)) {
                Ok(true) => None,
                Ok(false) => Some(Violation::NotAllowed {
                    package: package.to_string(),
                    licence: licence.clone(),
                }),
                Err(reason) => Some(Violation::NotUnderstood {
                    package: package.to_string(),
                    licence: licence.clone(),
                    reason,
                }),
            }
        })
        .collect()
}

/// Crates with an approved exception that are not compiled. Not a failure: an
/// approval may come before the crate, but one that stays unused should go.
pub fn unused_exceptions<'a>(packages: &Packages, policy: &'a LicencePolicy) -> Vec<&'a str> {
    policy
        .crates_with_exceptions()
        .filter(|name| {
            !packages
                .iter()
                .any(|package| package.name == *name && package.usage != Usage::NotCompiled)
        })
        .collect()
}
