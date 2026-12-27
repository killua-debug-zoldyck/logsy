//! Made-up `cargo metadata` and `cargo tree` output, and crate folders.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use licence_check::{CompiledTrees, LicencePolicy, Packages};
use serde_json::{Value, json};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn policy(text: &str) -> LicencePolicy {
    must(LicencePolicy::parse(text))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-licence-check-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    /// Writes `name` (a path below the folder), with the folders it needs.
    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            must(fs::create_dir_all(parent));
        }
        must(fs::write(path, content));
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// How Logsy uses a made-up package.
#[derive(Clone, Copy, PartialEq)]
pub enum Use {
    Product,
    BuildTime,
    Tooling,
    LockedOnly,
}

struct FakePackage {
    name: String,
    version: String,
    licence: Option<String>,
    used: Use,
    depends_on: Vec<String>,
}

/// A workspace with the member `logsy-app` and third-party packages, whose
/// folders are below `folder`.
pub struct Workspace {
    pub folder: Folder,
    packages: Vec<FakePackage>,
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            folder: Folder::new(),
            packages: Vec::new(),
        }
    }

    pub fn with(self, name: &str, licence: &str, used: Use) -> Self {
        self.with_version(name, "1.0.0", Some(licence), used)
    }

    pub fn with_version(
        mut self,
        name: &str,
        version: &str,
        licence: Option<&str>,
        used: Use,
    ) -> Self {
        self.packages.push(FakePackage {
            name: name.to_owned(),
            version: version.to_owned(),
            licence: licence.map(str::to_owned),
            used,
            depends_on: Vec::new(),
        });
        self
    }

    /// Makes the package added last depend on `name`.
    pub fn depending_on(mut self, name: &str) -> Self {
        if let Some(package) = self.packages.last_mut() {
            package.depends_on.push(name.to_owned());
        }
        self
    }

    pub fn packages(&self) -> Packages {
        must(Packages::new(&self.metadata(), &self.trees()))
    }

    pub fn metadata(&self) -> String {
        let id = |name: &str, version: &str| format!("registry#{name}@{version}");
        let id_of = |name: &str| {
            self.packages
                .iter()
                .find(|package| package.name == name)
                .map(|package| id(&package.name, &package.version))
        };
        let mut packages = vec![json!({
            "name": "logsy-app", "version": "0.0.0", "id": "path#logsy-app",
            "license": null, "source": null,
            "manifest_path": self.folder.0.join("app/Cargo.toml"),
        })];
        let direct: Vec<Value> = self
            .packages
            .iter()
            .filter(|package| package.used != Use::LockedOnly)
            .map(|package| json!({ "pkg": id(&package.name, &package.version) }))
            .collect();
        let mut nodes = vec![json!({ "id": "path#logsy-app", "deps": direct })];
        for FakePackage {
            name,
            version,
            licence,
            depends_on,
            ..
        } in &self.packages
        {
            packages.push(json!({
                "name": name, "version": version, "id": id(name, version),
                "license": licence, "source": "registry",
                "manifest_path": self.folder.0.join(name).join("Cargo.toml"),
            }));
            let deps: Vec<Value> = depends_on
                .iter()
                .filter_map(|used| id_of(used))
                .map(|id| json!({ "pkg": id }))
                .collect();
            nodes.push(json!({ "id": id(name, version), "deps": deps }));
        }
        json!({
            "packages": packages,
            "resolve": { "nodes": nodes },
            "workspace_root": self.folder.0,
        })
        .to_string()
    }

    pub fn trees(&self) -> CompiledTrees {
        let tree = |uses: &[Use]| {
            let mut text = String::from("logsy-app v0.0.0 (C:\\somewhere\\logsy-app)\n");
            for FakePackage {
                name,
                version,
                used,
                ..
            } in &self.packages
            {
                if uses.contains(used) {
                    text.push_str(&format!("{name} v{version}\n{name} v{version} (*)\n"));
                }
            }
            text
        };
        CompiledTrees {
            product: tree(&[Use::Product]),
            product_and_build: tree(&[Use::Product, Use::BuildTime]),
            workspace: tree(&[Use::Product, Use::BuildTime, Use::Tooling]),
        }
    }
}
