use std::fmt;

/// One way the dependency graph breaks the architecture rules.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Violation {
    /// A workspace crate depends on another in a way the allowlist forbids.
    ForbiddenEdge {
        /// The depending crate.
        from: String,
        /// The crate depended on.
        to: String,
    },
    /// A workspace crate has no allowlist entry.
    MissingFromAllowlist {
        /// The workspace crate.
        crate_name: String,
    },
    /// The allowlist names a crate that is not a workspace member.
    UnknownAllowlistCrate {
        /// The crate named in the allowlist.
        crate_name: String,
    },
    /// Workspace crates depend on each other in a cycle.
    Cycle {
        /// The crates in the cycle, starting and ending with the same crate.
        path: Vec<String>,
    },
    /// A UI framework crate is in a core crate's normal dependency tree.
    UiCrateInCoreCrate {
        /// The dependency path from the core crate to the UI crate.
        path: Vec<String>,
    },
    /// A renderer other than glow is in the Windows build.
    ForbiddenRenderer {
        /// The dependency path from a workspace crate to the renderer.
        path: Vec<String>,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForbiddenEdge { from, to } => write!(
                formatter,
                "dependency {from} -> {to} is not in the allowlist; \
                 change docs/how-it-works/architecture.html and the allowlist together if it is intended"
            ),
            Self::MissingFromAllowlist { crate_name } => write!(
                formatter,
                "workspace crate {crate_name} has no allowlist entry; add `{crate_name} ->` \
                 with its permitted Logsy dependencies"
            ),
            Self::UnknownAllowlistCrate { crate_name } => write!(
                formatter,
                "allowlist entry {crate_name} is not a workspace member; \
                 the allowlist lists only crates that exist"
            ),
            Self::Cycle { path } => {
                write!(formatter, "dependency cycle: {}", path.join(" -> "))
            }
            Self::UiCrateInCoreCrate { path } => write!(
                formatter,
                "a UI framework crate is a normal dependency outside {}: {}",
                crate::UI_APPLICATION_CRATE,
                path.join(" -> ")
            ),
            Self::ForbiddenRenderer { path } => write!(
                formatter,
                "a renderer other than glow is in the build: {}",
                path.join(" -> ")
            ),
        }
    }
}
