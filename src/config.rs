use miette::{Diagnostic, Result};
use postgres_types::Type;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    str::FromStr,
};

use crate::error::Warning;

#[derive(Debug, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct Config {
    /// Generate field metadata for queries
    #[serde(rename = "generate-field-metadata")]
    pub generate_field_metadata: bool,
    /// Use `podman` instead of `docker`
    pub podman: bool,
    /// Directory containing the queries
    pub queries: PathBuf,
    /// Destination folder for generated modules
    pub destination: PathBuf,
    /// Generate synchronous rust code
    pub sync: bool,
    /// Generate asynchronous rust code
    pub r#async: bool,
    /// Ignore query files prefixed with underscore
    #[serde(rename = "ignore-underscore-files")]
    pub ignore_underscore_files: bool,
    /// Container image to use for `schema` command
    #[serde(rename = "container-image")]
    pub container_image: String,
    /// Container wait time in milliseconds after health check
    #[serde(rename = "container-wait")]
    pub container_wait: u64,
    /// Make bind functions private to force usage of params() method
    #[serde(rename = "params-only")]
    pub params_only: bool,
    /// Name of a crate providing the client scaffold. When set, the generated
    /// crate depends on it instead of emitting its own copy of the scaffold.
    #[serde(rename = "shared-runtime")]
    pub shared_runtime: Option<String>,
    /// Derive `Debug` on the generated row and parameter structs
    #[serde(rename = "derive-debug")]
    pub derive_debug: bool,
    /// Emit the `wasm-async`/`wasm-sync` cargo features on the generated crate
    #[serde(rename = "wasm-features")]
    pub wasm_features: bool,
    /// List of static files to copy into the generated directory
    #[serde(rename = "static")]
    pub static_files: Vec<StaticFile>,
    /// Use workspace dependencies
    #[serde(rename = "use-workspace-deps")]
    pub use_workspace_deps: UseWorkspaceDeps,
    /// Options to configure code style of generated code
    pub style: Style,
    /// Custom type settings
    pub types: Types,
    /// The Cargo.toml manifest configuration
    pub manifest: cargo_toml::Manifest,
    /// Requires all queries to be typed, otherwise generation will fail
    #[serde(rename = "require-typed")]
    pub require_typed: bool,
}

impl Config {
    /// Create config from file
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let contents = fs::read_to_string(path)?;
        let mut config: Config = toml::from_str(&contents)?;

        warn_on_ignored_package_fields(&contents);

        let package = config.manifest.package.get_or_insert_with(default_package);
        enforce_cornucopia_controlled_fields(package);

        config.check_deprecated_fields();

        Ok(config)
    }

    fn check_deprecated_fields(&self) {
        if !self.types.type_traits_mapping.is_empty() {
            Warning::DeprecatedTypeTraitsMapping.emit();
        }
        if !self.types.type_attributes_mapping.is_empty() {
            Warning::DeprecatedTypeAttributesMapping.emit();
        }
    }

    pub fn builder_from_file<P: AsRef<Path>>(path: P) -> Result<ConfigBuilder, ConfigError> {
        Ok(ConfigBuilder {
            config: Config::from_file(path)?,
        })
    }

    /// Create a new builder with default values
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::default()
    }

    /// The configuration of the shared runtime crate this config points at.
    ///
    /// Generated crates depend on the runtime crate by the name given in
    /// `shared-runtime`, so that name is what the crate has to be called,
    /// rather than `manifest.package.name`. That also lets a single config
    /// file describe both crates. The runtime crate holds the scaffold, so it
    /// cannot defer to one itself.
    pub(crate) fn as_runtime(&self) -> Self {
        let mut config = self.clone();

        if let Some(name) = config.shared_runtime.take() {
            let package = config.manifest.package.get_or_insert_with(default_package);
            package.name = name;
        }

        config
    }

    pub(crate) fn get_type_mapping(&self, ty: &Type) -> Option<&TypeMapping> {
        let key = format!("{}.{}", ty.schema(), ty.name());
        self.types.mapping.get(&key)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            podman: false,
            container_image: "docker.io/library/postgres:latest".to_string(),
            generate_field_metadata: false,
            container_wait: 250,
            queries: PathBuf::from_str("queries/").unwrap(),
            destination: PathBuf::from_str("cornucopia").unwrap(),
            sync: false,
            r#async: true,
            ignore_underscore_files: false,
            params_only: false,
            shared_runtime: None,
            derive_debug: true,
            wasm_features: true,
            types: Types {
                mapping: HashMap::new(),
                derive_traits: vec![],
                custom: HashMap::new(),
                domains: HashMap::new(),
                type_traits_mapping: HashMap::new(),
                type_attributes_mapping: HashMap::new(),
            },
            manifest: default_manifest(),
            style: Style::default(),
            static_files: vec![],
            use_workspace_deps: UseWorkspaceDeps::Bool(false),
            require_typed: false,
        }
    }
}

/// The Rust type a domain maps to, and how values cross to PostgreSQL.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
#[serde(from = "DomainMappingToml")]
pub struct DomainMapping {
    pub rust_type: String,
    /// Converts through the domain's base type instead of requiring `ToSql`/`FromSql` on
    /// `rust_type`. Writing borrows the base value through `AsRef<B>`, where `B` is `str` for a
    /// text base, `[u8]` for `bytea` and the base's own Rust type otherwise. Reading decodes
    /// the base type and converts it through `TryFrom<B::Owned>`, so a value that fails the
    /// type's own checks is a decoding error.
    pub via_base: bool,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum DomainMappingToml {
    Simple(String),
    Detailed {
        #[serde(rename = "type")]
        rust_type: String,
        #[serde(default, rename = "via-base")]
        via_base: bool,
    },
}

impl From<DomainMappingToml> for DomainMapping {
    fn from(toml: DomainMappingToml) -> Self {
        match toml {
            DomainMappingToml::Simple(rust_type) => Self {
                rust_type,
                via_base: false,
            },
            DomainMappingToml::Detailed {
                rust_type,
                via_base,
            } => Self {
                rust_type,
                via_base,
            },
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum StaticFile {
    Simple(PathBuf),
    Detailed {
        path: PathBuf,
        #[serde(default, rename = "hard-link")]
        hard_link: bool,
        #[serde(rename = "destination")]
        destination: Option<PathBuf>,
    },
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum UseWorkspaceDeps {
    Bool(bool),
    Path(PathBuf),
}

impl Default for UseWorkspaceDeps {
    fn default() -> Self {
        UseWorkspaceDeps::Bool(false)
    }
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct Types {
    /// Mapping for postgres to rust types
    pub mapping: HashMap<String, TypeMapping>,
    /// Derive traits added to all generated row structs and custom types
    #[serde(rename = "derive-traits")]
    pub derive_traits: Vec<String>,
    /// Configuration for custom postgres types (enums, composites, domains)
    #[serde(default)]
    pub custom: HashMap<String, CustomTypeConfig>,
    /// Maps a domain's name to a Rust type used in its place.
    ///
    /// By default, an unmapped domain is transparently treated as its base type: parameters
    /// need no SQL cast and rows are read as the base type. Naming a domain here overrides
    /// that default: generated parameter structs take the mapped type by reference and row
    /// structs return it by value, instead of the base type.
    ///
    /// A plain mapping uses the named type as-is, so it must implement `postgres_types::ToSql`
    /// and `FromSql` such that it accepts the domain itself, not its base type (typically by
    /// matching `postgres_types::Kind::Domain` in `accepts` rather than the base type's
    /// `Kind::Simple`/etc). A `via-base` mapping instead converts through the base type, so
    /// the named type needs no PostgreSQL traits at all: see [`DomainMapping`].
    #[serde(default)]
    pub domains: HashMap<String, DomainMapping>,
    /// Mapping for custom postgres types (eg. domains, enums, etc) to derive traits
    /// Deprecated: use `custom` instead
    #[serde(rename = "type-traits-mapping", default)]
    pub type_traits_mapping: HashMap<String, Vec<String>>,
    /// Mapping for custom postgres types to arbitrary attributes (e.g., repr, cfg)
    /// Deprecated: use `custom` instead
    #[serde(rename = "type-attributes-mapping", default)]
    pub type_attributes_mapping: HashMap<String, Vec<String>>,
}

/// Configuration for a custom PostgreSQL type (enum, composite, or domain)
#[derive(Debug, Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct CustomTypeConfig {
    /// Derive traits to add to this type
    #[serde(rename = "derive-traits", default)]
    pub derive_traits: Vec<String>,
    /// Attributes to add to this type (e.g., repr(u8))
    #[serde(default)]
    pub attributes: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
#[non_exhaustive]
pub enum TypeMapping {
    Simple(String),
    Detailed {
        /// The target Rust type to use in generated code
        #[serde(rename = "rust-type")]
        rust_type: String,
        /// The borrowed counterpart of the Rust type, with explicit lifetime (e.g., `MyType<'a>`)
        #[serde(default, rename = "borrowed-type")]
        borrowed_type: Option<String>,
        /// Whether this type implements the `Copy` trait
        #[serde(default = "default_true", rename = "is-copy")]
        is_copy: bool,
        /// Rust attributes to apply to fields on owned structs (non-nullable variant)
        #[serde(default)]
        attributes: Vec<String>,
        /// Rust attributes to apply to fields on borrowed structs (non-nullable variant)
        #[serde(default, rename = "attributes-borrowed")]
        attributes_borrowed: Vec<String>,
        /// Rust attributes to apply to fields on owned structs when the column is nullable
        /// (i.e., the field is `Option<T>`). Falls back to `attributes` when empty.
        #[serde(default, rename = "attributes-nullable")]
        attributes_nullable: Vec<String>,
        /// Rust attributes to apply to fields on borrowed structs when the column is nullable.
        /// Falls back to `attributes-borrowed` when empty.
        #[serde(default, rename = "attributes-borrowed-nullable")]
        attributes_borrowed_nullable: Vec<String>,
    },
}

impl TypeMapping {
    /// Returns the `(owned, borrowed)` field attributes for this mapping, picking the
    /// nullable variants when `is_nullable` is true and they are explicitly populated.
    /// An empty nullable list falls back to the non-nullable list, preserving the
    /// previous behaviour for mappings that do not configure nullable variants.
    pub fn get_attributes(&self, is_nullable: bool) -> (Vec<String>, Vec<String>) {
        match self {
            TypeMapping::Simple(_) => (Vec::new(), Vec::new()),
            TypeMapping::Detailed {
                attributes,
                attributes_borrowed,
                attributes_nullable,
                attributes_borrowed_nullable,
                ..
            } => {
                if is_nullable {
                    let owned = if attributes_nullable.is_empty() {
                        attributes.clone()
                    } else {
                        attributes_nullable.clone()
                    };
                    let borrowed = if attributes_borrowed_nullable.is_empty() {
                        attributes_borrowed.clone()
                    } else {
                        attributes_borrowed_nullable.clone()
                    };
                    (owned, borrowed)
                } else {
                    (attributes.clone(), attributes_borrowed.clone())
                }
            }
        }
    }

    pub fn get_borrowed_type(&self) -> Option<&str> {
        match self {
            TypeMapping::Simple(_) => None,
            TypeMapping::Detailed { borrowed_type, .. } => borrowed_type.as_deref(),
        }
    }
}

/// The first Rust version with edition 2024.
const MIN_RUST_VERSION: (u64, u64) = (1, 85);

/// Overwrite the fields on the generated crate's `[package]` that are
/// determined by cornucopia rather than the user. A `rust-version` is kept
/// unless it is below the one the generated code needs.
fn enforce_cornucopia_controlled_fields(package: &mut cargo_toml::Package) {
    package.edition = cargo_toml::Inheritable::Set(cargo_toml::Edition::E2024);
    match &package.rust_version {
        Some(version) if rust_version_is_supported(version) => {}
        Some(_) => {
            Warning::LowManifestRustVersion.emit();
            package.rust_version = Some(min_rust_version());
        }
        None => package.rust_version = Some(min_rust_version()),
    }
}

fn min_rust_version() -> cargo_toml::Inheritable<String> {
    let (major, minor) = MIN_RUST_VERSION;
    cargo_toml::Inheritable::Set(format!("{major}.{minor}"))
}

/// The workspace value is out of reach here, so an inherited one is trusted.
fn rust_version_is_supported(version: &cargo_toml::Inheritable<String>) -> bool {
    let cargo_toml::Inheritable::Set(version) = version else {
        return true;
    };
    let mut parts = version.split('.').map(str::parse::<u64>);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) >= MIN_RUST_VERSION,
        _ => false,
    }
}

/// Warn when the user has set fields in `[manifest.package]` that cornucopia
/// will silently override. We re-parse the raw TOML because the deserialized
/// `cargo_toml` types fill in defaults that look identical to explicit values.
fn warn_on_ignored_package_fields(contents: &str) {
    let Ok(raw) = toml::from_str::<toml::Value>(contents) else {
        return;
    };
    let Some(package) = raw.get("manifest").and_then(|m| m.get("package")) else {
        return;
    };
    if package.get("edition").is_some() {
        Warning::IgnoredManifestEdition.emit();
    }
}

fn default_package() -> cargo_toml::Package {
    let mut package = cargo_toml::Package::new("cornucopia", cargo_toml::SemVer::new(0, 0, 0));
    enforce_cornucopia_controlled_fields(&mut package);
    package.publish = cargo_toml::Inheritable::Set(cargo_toml::Publish::Flag(false));
    package
}

#[allow(deprecated)]
fn default_manifest() -> cargo_toml::Manifest {
    cargo_toml::Manifest {
        package: Some(default_package()),
        workspace: None,
        dependencies: Default::default(),
        dev_dependencies: Default::default(),
        build_dependencies: Default::default(),
        target: Default::default(),
        features: Default::default(),
        replace: Default::default(),
        patch: Default::default(),
        lib: None,
        profile: cargo_toml::Profiles::default(),
        badges: Default::default(),
        bin: vec![],
        bench: vec![],
        test: vec![],
        example: vec![],
        lints: cargo_toml::Inheritable::default(),
    }
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct Style {
    /// Enforces all enum variants to use CamelCase, leaving postgres value in-tact
    #[serde(rename = "enum-variant-camel-case")]
    pub enum_variant_camel_case: bool,
}

#[derive(Debug, Default, Clone)]
pub struct ConfigBuilder {
    config: Config,
}

impl ConfigBuilder {
    /// Use `podman` instead of `docker`
    pub fn podman(mut self, podman: bool) -> Self {
        self.config.podman = podman;
        self
    }

    /// Set container image to use for schema command
    pub fn container_image(mut self, container_image: impl Into<String>) -> Self {
        self.config.container_image = container_image.into();
        self
    }

    /// Set container wait time in milliseconds after health check
    pub fn container_wait(mut self, container_wait: u64) -> Self {
        self.config.container_wait = container_wait;
        self
    }

    /// Set directory containing the queries
    pub fn queries(mut self, queries: impl Into<PathBuf>) -> Self {
        self.config.queries = queries.into();
        self
    }

    /// Set just the package name, keeping other package defaults
    pub fn name(mut self, name: impl Into<String>) -> Self {
        let package = self.config.manifest.package.get_or_insert_with(|| {
            let mut package = default_package();
            package.version = cargo_toml::Inheritable::Set(cargo_toml::SemVer::new(0, 1, 0));
            package
        });
        package.name = name.into();
        self
    }

    /// Set destination folder for generated modules
    pub fn destination(mut self, destination: impl Into<PathBuf>) -> Self {
        self.config.destination = destination.into();
        self
    }

    /// Generate synchronous rust code
    pub fn sync(mut self, sync: bool) -> Self {
        self.config.sync = sync;
        self
    }

    /// Generate asynchronous rust code
    pub fn r#async(mut self, r#async: bool) -> Self {
        self.config.r#async = r#async;
        self
    }

    /// Enable or disable generation of field metadata for queries
    pub fn generate_field_metadata(mut self, generate: bool) -> Self {
        self.config.generate_field_metadata = generate;
        self
    }

    /// Ignore query files prefixed with underscore
    pub fn ignore_underscore_files(mut self, ignore_underscore_files: bool) -> Self {
        self.config.ignore_underscore_files = ignore_underscore_files;
        self
    }

    /// Make bind functions private to force usage of params() method
    pub fn params_only(mut self, params_only: bool) -> Self {
        self.config.params_only = params_only;
        self
    }

    /// Requires all queries to be typed, otherwise generation will fail
    pub fn require_typed(mut self, require_typed: bool) -> Self {
        self.config.require_typed = require_typed;
        self
    }

    /// Depend on a shared runtime crate instead of emitting the client scaffold
    pub fn shared_runtime(mut self, shared_runtime: impl Into<String>) -> Self {
        self.config.shared_runtime = Some(shared_runtime.into());
        self
    }

    /// Derive `Debug` on the generated row and parameter structs
    pub fn derive_debug(mut self, derive_debug: bool) -> Self {
        self.config.derive_debug = derive_debug;
        self
    }

    /// Emit the `wasm-async`/`wasm-sync` cargo features on the generated crate
    pub fn wasm_features(mut self, wasm_features: bool) -> Self {
        self.config.wasm_features = wasm_features;
        self
    }

    /// Set custom type settings
    pub fn types(mut self, types: Types) -> Self {
        self.config.types = types;
        self
    }

    /// Set the entire Cargo.toml manifest
    pub fn manifest(mut self, manifest: cargo_toml::Manifest) -> Self {
        self.config.manifest = manifest;
        self
    }

    /// Set package metadata for the generated `Cargo.toml`
    pub fn package(mut self, package: cargo_toml::Package) -> Self {
        self.config.manifest.package = Some(package);
        self
    }

    /// Set style options for generated code
    pub fn style(mut self, style: Style) -> Self {
        self.config.style = style;
        self
    }

    /// Add a static file to copy
    pub fn add_static_file(mut self, file: StaticFile) -> Self {
        self.config.static_files.push(file);
        self
    }

    /// Set static files to copy
    pub fn static_files(mut self, files: Vec<StaticFile>) -> Self {
        self.config.static_files = files;
        self
    }

    /// Configure workspace dependencies
    pub fn use_workspace_deps(mut self, use_workspace_deps: UseWorkspaceDeps) -> Self {
        self.config.use_workspace_deps = use_workspace_deps;
        self
    }

    /// Add a type mapping
    pub fn add_type_mapping(mut self, key: impl Into<String>, mapping: TypeMapping) -> Self {
        self.config.types.mapping.insert(key.into(), mapping);
        self
    }

    /// Map a domain's name to a Rust type used in its place
    pub fn add_domain_mapping(
        mut self,
        domain: impl Into<String>,
        rust_type: impl Into<String>,
    ) -> Self {
        self.config.types.domains.insert(
            domain.into(),
            DomainMapping {
                rust_type: rust_type.into(),
                via_base: false,
            },
        );
        self
    }

    /// Map a domain's name to a Rust type that converts through the domain's base type
    pub fn add_domain_mapping_via_base(
        mut self,
        domain: impl Into<String>,
        rust_type: impl Into<String>,
    ) -> Self {
        self.config.types.domains.insert(
            domain.into(),
            DomainMapping {
                rust_type: rust_type.into(),
                via_base: true,
            },
        );
        self
    }

    /// Add a derive trait for all generated structs/types
    pub fn add_derive_trait(mut self, trait_name: impl Into<String>) -> Self {
        self.config.types.derive_traits.push(trait_name.into());
        self
    }

    /// Set derive traits for all generated structs/types
    pub fn derive_traits(mut self, traits: Vec<impl Into<String>>) -> Self {
        self.config.types.derive_traits = traits.into_iter().map(Into::into).collect();
        self
    }

    /// Add a type-specific trait mapping
    pub fn add_type_trait_mapping(
        mut self,
        type_name: impl Into<String>,
        traits: Vec<impl Into<String>>,
    ) -> Self {
        self.config.types.type_traits_mapping.insert(
            type_name.into(),
            traits.into_iter().map(Into::into).collect(),
        );
        self
    }

    /// Add a dependency to the generated Cargo.toml
    pub fn add_dependency(
        mut self,
        name: impl Into<String>,
        dependency: cargo_toml::Dependency,
    ) -> Self {
        self.config
            .manifest
            .dependencies
            .insert(name.into(), dependency);
        self
    }

    /// Build the Config
    pub fn build(self) -> Config {
        self.config
    }
}

#[derive(Debug, thiserror::Error, Diagnostic)]
#[non_exhaustive]
pub enum ConfigError {
    #[error("Failed to read config file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to parse TOML: {0}")]
    Toml(#[from] toml::de::Error),
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn debug_is_derived_unless_switched_off() {
        assert!(toml::from_str::<Config>("").unwrap().derive_debug);
        let config: Config = toml::from_str("derive-debug = false").unwrap();
        assert!(!config.derive_debug);
    }

    #[test]
    fn manifest_dependencies_without_package_preserves_default_package() {
        let toml_content = r#"
queries = "db/queries"

[manifest.dependencies.jiff]
version = "0.2"
"#;

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let config = Config::from_file(tmpfile.path()).unwrap();

        let package = config
            .manifest
            .package
            .expect("package section should be preserved when only dependencies are specified");
        assert_eq!(package.name, "cornucopia");
        assert_eq!(
            package.publish,
            cargo_toml::Inheritable::Set(cargo_toml::Publish::Flag(false))
        );
    }

    #[test]
    fn runtime_config_takes_its_name_from_the_shared_runtime_option() {
        let toml_content = r#"
shared-runtime = "db-runtime"

[manifest.package]
name = "queries"
version = "2.0.0"
"#;

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let runtime = Config::from_file(tmpfile.path()).unwrap().as_runtime();

        let package = runtime
            .manifest
            .package
            .expect("package section should exist");
        assert_eq!(
            package.name, "db-runtime",
            "generated crates depend on the runtime by that name"
        );
        assert_eq!(package.version().to_string(), "2.0.0");
        assert!(
            runtime.shared_runtime.is_none(),
            "the runtime crate holds the scaffold, it cannot defer to one"
        );
    }

    #[test]
    fn runtime_config_keeps_the_package_name_without_shared_runtime() {
        let config = Config::builder().name("db-runtime").build().as_runtime();

        let package = config
            .manifest
            .package
            .expect("package section should exist");
        assert_eq!(package.name, "db-runtime");
    }

    #[test]
    fn domain_mapping_is_parsed_from_the_domains_table() {
        let toml_content = r#"
queries = "db/queries"

[types.domains]
iccid = "vibe_sim::Iccid"
"#;

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let config = Config::from_file(tmpfile.path()).unwrap();

        assert_eq!(
            config.types.domains.get("iccid"),
            Some(&DomainMapping {
                rust_type: "vibe_sim::Iccid".into(),
                via_base: false,
            })
        );
    }

    #[test]
    fn a_via_base_domain_mapping_is_parsed_from_a_table() {
        let toml_content = r#"
queries = "db/queries"

[types.domains]
iccid = { type = "vibe_sim::Iccid", via-base = true }
"#;

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let config = Config::from_file(tmpfile.path()).unwrap();

        assert_eq!(
            config.types.domains.get("iccid"),
            Some(&DomainMapping {
                rust_type: "vibe_sim::Iccid".into(),
                via_base: true,
            })
        );
    }

    #[test]
    fn type_mapping_attributes_select_nullable_variant() {
        let detailed = TypeMapping::Detailed {
            rust_type: "time::OffsetDateTime".into(),
            borrowed_type: None,
            is_copy: true,
            attributes: vec![r#"serde(with = "time::serde::rfc3339")"#.into()],
            attributes_borrowed: vec!["doc(hidden)".into()],
            attributes_nullable: vec![r#"serde(with = "time::serde::rfc3339::option")"#.into()],
            attributes_borrowed_nullable: Vec::new(),
        };

        let (owned, borrowed) = detailed.get_attributes(false);
        assert_eq!(owned, vec![r#"serde(with = "time::serde::rfc3339")"#]);
        assert_eq!(borrowed, vec!["doc(hidden)"]);

        let (owned_n, borrowed_n) = detailed.get_attributes(true);
        assert_eq!(
            owned_n,
            vec![r#"serde(with = "time::serde::rfc3339::option")"#],
            "nullable variant should be picked when populated"
        );
        assert_eq!(
            borrowed_n,
            vec!["doc(hidden)"],
            "empty nullable list should fall back to the non-nullable list"
        );

        let simple = TypeMapping::Simple("i32".into());
        assert_eq!(
            simple.get_attributes(true),
            (Vec::<String>::new(), Vec::<String>::new())
        );
    }

    #[test]
    fn user_controlled_package_fields_are_respected() {
        let toml_content = r#"
queries = "db/queries"

[manifest.package]
name = "custom-name"
version = "1.0.0"
publish = false
"#;

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let config = Config::from_file(tmpfile.path()).unwrap();

        let package = config
            .manifest
            .package
            .expect("package section should exist");
        assert_eq!(package.name, "custom-name");
        assert_eq!(package.version().to_string(), "1.0.0");
    }

    #[test]
    fn cornucopia_controlled_package_fields_are_overridden() {
        let toml_content = r#"
queries = "db/queries"

[manifest.package]
name = "custom-name"
edition = "2021"
rust-version = "1.70"
"#;

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let config = Config::from_file(tmpfile.path()).unwrap();

        let package = config
            .manifest
            .package
            .expect("package section should exist");
        assert_eq!(
            package.edition,
            cargo_toml::Inheritable::Set(cargo_toml::Edition::E2024)
        );
        assert_eq!(package.rust_version(), Some("1.85"));
    }

    fn rust_version_of(value: &str) -> Option<cargo_toml::Inheritable<String>> {
        let toml_content = format!(
            r#"
queries = "db/queries"

[manifest.package]
name = "custom-name"
rust-version = {value}
"#
        );

        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        tmpfile.write_all(toml_content.as_bytes()).unwrap();

        let config = Config::from_file(tmpfile.path()).unwrap();
        config.manifest.package.unwrap().rust_version
    }

    #[test]
    fn higher_rust_version_is_kept() {
        assert_eq!(
            rust_version_of(r#""1.99.0""#),
            Some(cargo_toml::Inheritable::Set("1.99.0".into()))
        );
    }

    #[test]
    fn inherited_rust_version_is_kept() {
        assert!(matches!(
            rust_version_of("{ workspace = true }"),
            Some(cargo_toml::Inheritable::Inherited)
        ));
    }
}
