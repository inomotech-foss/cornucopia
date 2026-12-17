use std::rc::Rc;

use heck::ToUpperCamelCase;
use indexmap::{IndexMap, map::Entry};
use postgres_types::{Kind, Type};

use crate::{
    codegen::{DependencyAnalysis, GenCtx, idx_char},
    config::{Config, DomainMapping, TypeMapping},
    parser::Span,
    read_queries::ModuleInfo,
    utils::SchemaKey,
};

use self::error::Error;

/// A struct containing a postgres type and its Rust-equivalent.
#[derive(PartialEq, Eq, Debug, Clone)]
pub(crate) enum CornucopiaType {
    Simple {
        pg_ty: Type,
        rust_name: String,
        /// The borrowed counterpart type name, with explicit lifetime (e.g., `MyType<'a>`)
        borrowed_name: Option<String>,
        is_copy: bool,
        /// Set for a `via-base` domain mapping: values cross through the base type.
        via_base: Option<BaseConversion>,
    },
    Array {
        inner: Rc<CornucopiaType>,
    },
    Domain {
        pg_ty: Type,
        inner: Rc<CornucopiaType>,
    },
    Custom {
        pg_ty: Type,
        struct_name: String,
        is_copy: bool,
        is_params: bool,
        /// Whether this composite's own `Borrowed`/`Params` struct declares a lifetime, i.e.
        /// whether any of its fields is genuinely borrowed. A reference to it elsewhere (as a
        /// field, or in params position) must match: writing `{struct}Borrowed<'a>` when the
        /// struct itself has no `<'a>` is a compile error (E0107), not just an unused one.
        needs_lifetime: bool,
    },
}

/// The base type a `via-base` mapped domain converts through.
#[derive(PartialEq, Eq, Debug, Clone)]
pub(crate) struct BaseConversion {
    /// What the mapped type lends through `AsRef`, such as `str`, or for a `Copy` base the
    /// base type made with `From<&T>`.
    pub borrowed: String,
    /// What the mapped type is built from through `TryFrom`, such as `String`.
    pub owned: String,
    /// Whether the base is `Copy` and written by value rather than lent.
    pub by_value: bool,
}

impl BaseConversion {
    /// The conversion for a domain over `base`, or `None` when its Rust type has no plain
    /// borrowed and owned form to convert through.
    fn of(base: &Type) -> Option<Self> {
        let (rust_name, is_copy) = simple_rust_type(base)?;
        let (borrowed, owned, by_value) = match rust_name {
            "String" => ("str", "String", false),
            "Vec<u8>" => ("[u8]", "Vec<u8>", false),
            _ if is_copy => (rust_name, rust_name, true),
            _ => return None,
        };
        Some(Self {
            borrowed: borrowed.to_string(),
            owned: owned.to_string(),
            by_value,
        })
    }
}

impl BaseConversion {
    /// The runtime wrapper that writes the mapped type as its base.
    fn writer(&self) -> &'static str {
        if self.by_value { "IntoBase" } else { "AsBase" }
    }
}

/// The Rust type a simple PostgreSQL type reads as, and whether it is `Copy`.
fn simple_rust_type(ty: &Type) -> Option<(&'static str, bool)> {
    Some(match *ty {
        Type::BOOL => ("bool", true),
        Type::CHAR => ("i8", true),
        Type::INT2 => ("i16", true),
        Type::INT4 => ("i32", true),
        Type::INT8 => ("i64", true),
        Type::FLOAT4 => ("f32", true),
        Type::FLOAT8 => ("f64", true),
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => ("String", false),
        Type::BYTEA => ("Vec<u8>", false),
        Type::TIMESTAMP => ("chrono::NaiveDateTime", true),
        Type::TIMESTAMPTZ => ("chrono::DateTime<chrono::FixedOffset>", true),
        Type::DATE => ("chrono::NaiveDate", true),
        Type::TIME => ("chrono::NaiveTime", true),
        Type::JSON | Type::JSONB => ("serde_json::Value", false),
        Type::UUID => ("uuid::Uuid", true),
        Type::INET => ("std::net::IpAddr", true),
        Type::MACADDR => ("eui48::MacAddress", true),
        Type::NUMERIC => ("rust_decimal::Decimal", true),
        ref ty
            if (ty.name() == "citext"
                || ty.name() == "ltree"
                || ty.name() == "lquery"
                || ty.name() == "ltxtquery") =>
        {
            ("String", false)
        }
        _ => return None,
    })
}

impl CornucopiaType {
    /// How a `via-base` mapped domain converts, or `None` for any other type.
    pub(crate) fn via_base(&self) -> Option<&BaseConversion> {
        match self {
            CornucopiaType::Simple { via_base, .. } => via_base.as_ref(),
            _ => None,
        }
    }

    /// Whether this is a `via-base` mapped domain or an array of one.
    pub(crate) fn writes_via_base(&self) -> bool {
        match self {
            CornucopiaType::Array { inner } => inner.via_base().is_some(),
            _ => self.via_base().is_some(),
        }
    }

    /// [`Self::sql_wrapped`] for a field that may be nullable. A `via-base` mapped domain
    /// writes through `crate::AsBase`, or `crate::IntoBase` for a `Copy` base, each with a
    /// `Nullable` twin. An array of one writes through `crate::BaseArray` over those. All are
    /// made from the reference, so a query may hold them.
    pub(crate) fn sql_wrapped_field(
        &self,
        name: &str,
        is_nullable: bool,
        is_inner_nullable: bool,
    ) -> String {
        let nullable = if is_nullable { "Nullable" } else { "" };
        match self {
            CornucopiaType::Array { inner } if inner.via_base().is_some() => {
                let element = inner.base_writer(is_inner_nullable);
                format!("crate::{nullable}BaseArray::<_, {element}>::from_ref({name})")
            }
            _ if self.via_base().is_some() => {
                format!("{}::from_ref({name})", self.base_writer(is_nullable))
            }
            _ => self.sql_wrapped(name),
        }
    }

    /// The wrapper type a `via-base` mapped domain writes through.
    fn base_writer(&self, is_nullable: bool) -> String {
        let (CornucopiaType::Simple { rust_name, .. }, Some(base)) = (self, self.via_base()) else {
            unreachable!("only a `via-base` mapped domain writes through its base")
        };
        let nullable = if is_nullable { "Nullable" } else { "" };
        format!(
            "crate::{nullable}{}::<{rust_name}, {}>",
            base.writer(),
            base.borrowed
        )
    }

    /// The `FromSql` wrapper a `via-base` mapped domain, or an array of one, reads through,
    /// or `None` for any other type. An array is read whole into a `Vec`, so that a value the
    /// mapped type refuses fails the read instead of the iteration.
    pub(crate) fn base_row_wrapper(&self, is_inner_nullable: bool) -> Option<String> {
        match self {
            CornucopiaType::Array { inner } => {
                let (CornucopiaType::Simple { rust_name, .. }, Some(base)) =
                    (inner.as_ref(), inner.via_base())
                else {
                    return None;
                };
                let nullable = if is_inner_nullable { "Nullable" } else { "" };
                Some(format!(
                    "crate::{nullable}FromBaseArray<{rust_name}, {}>",
                    base.owned
                ))
            }
            CornucopiaType::Simple { rust_name, .. } => {
                let base = self.via_base()?;
                Some(format!("crate::FromBase<{rust_name}, {}>", base.owned))
            }
            _ => None,
        }
    }

    /// Is this type need a generic lifetime
    pub fn is_ref(&self) -> bool {
        match self {
            CornucopiaType::Simple {
                pg_ty:
                    Type::BYTEA
                    | Type::TEXT
                    | Type::VARCHAR
                    | Type::BPCHAR
                    | Type::NAME
                    | Type::JSON
                    | Type::JSONB,
                ..
            } => false,
            CornucopiaType::Simple { pg_ty: ty, .. }
                if (ty.name() == "citext"
                    || ty.name() == "ltree"
                    || ty.name() == "lquery"
                    || ty.name() == "ltxtquery") =>
            {
                false
            }
            CornucopiaType::Simple {
                borrowed_name: Some(_),
                ..
            } => true,
            // A mapped type with no `borrowed-type` (a mapped domain, notably) renders as
            // itself in `param_ty`/`brw_ty` regardless of `is_copy`: it needs a lifetime only
            // if it is actually `&str`/`&[u8]` under the hood (see `brw_ty`'s same fallback).
            // `!self.is_copy()` here would make a params struct whose only non-`Copy` fields
            // are such owned mapped types declare an unused lifetime (E0392).
            CornucopiaType::Simple { rust_name, .. } => {
                matches!(rust_name.as_str(), "String" | "Vec<u8>")
            }
            CornucopiaType::Domain { inner, .. } | CornucopiaType::Array { inner } => {
                inner.is_ref()
            }
            CornucopiaType::Custom {
                is_copy,
                needs_lifetime,
                ..
            } => !is_copy && *needs_lifetime,
        }
    }

    /// Is this type copyable
    pub fn is_copy(&self) -> bool {
        match self {
            CornucopiaType::Simple { is_copy, .. } | CornucopiaType::Custom { is_copy, .. } => {
                *is_copy
            }
            CornucopiaType::Domain { inner, .. } => inner.is_copy(),
            CornucopiaType::Array { .. } => false,
        }
    }

    /// Can this used in parameters as it is
    pub fn is_params(&self) -> bool {
        match self {
            CornucopiaType::Simple { .. } => true,
            CornucopiaType::Array { .. } => false,
            CornucopiaType::Domain { inner, .. } => inner.is_params(),
            CornucopiaType::Custom { is_params, .. } => *is_params,
        }
    }

    /// Wrap type to escape domains in parameters
    pub(crate) fn sql_wrapped(&self, name: &str) -> String {
        match self {
            CornucopiaType::Domain { inner, .. } => {
                format!("&crate::Domain({})", inner.sql_wrapped(name))
            }
            CornucopiaType::Array { inner } => match inner.as_ref() {
                CornucopiaType::Domain { inner, .. } => {
                    format!("&crate::DomainArray({})", inner.sql_wrapped(name))
                }
                _ => name.to_string(),
            },
            _ => name.to_string(),
        }
    }

    /// Wrap type to escape domains when writing to sql
    pub(crate) fn accept_to_sql(&self, ctx: &GenCtx) -> String {
        match self {
            CornucopiaType::Simple {
                rust_name,
                via_base: Some(base),
                ..
            } => format!("crate::{}::<{rust_name}, {}>", base.writer(), base.borrowed),
            CornucopiaType::Domain { inner, .. } => {
                format!("crate::Domain::<{}>", inner.accept_to_sql(ctx))
            }
            CornucopiaType::Array { inner } => match inner.as_ref() {
                CornucopiaType::Domain { inner, .. } => {
                    let ty = inner.accept_to_sql(ctx);
                    format!("crate::DomainArray::<{ty}, &[{ty}]>")
                }
                _ => self.param_ty(false, ctx),
            },
            _ => self.param_ty(false, ctx),
        }
    }

    /// Corresponding postgres type
    pub(crate) fn pg_ty(&self) -> &Type {
        match self {
            CornucopiaType::Simple { pg_ty, .. }
            | CornucopiaType::Custom { pg_ty, .. }
            | CornucopiaType::Domain { pg_ty, .. } => pg_ty,
            CornucopiaType::Array { inner } => inner.pg_ty(),
        }
    }

    /// Code to transform its borrowed type to its owned one
    pub(crate) fn owning_call(
        &self,
        name: &str,
        is_nullable: bool,
        is_inner_nullable: bool,
    ) -> String {
        // An array of a `via-base` mapped domain is read owned.
        if self.is_copy()
            || matches!(self, CornucopiaType::Array { inner } if inner.via_base().is_some())
        {
            return name.into();
        }

        if is_nullable {
            let into = self.owning_call("v", false, is_inner_nullable);
            return format!("{name}.map(|v| {into})");
        }

        match self {
            CornucopiaType::Simple { pg_ty, .. } if matches!(*pg_ty, Type::JSON | Type::JSONB) => {
                format!("serde_json::from_str({name}.0.get()).unwrap()")
            }
            CornucopiaType::Array { inner, .. } => {
                let inner = inner.owning_call("v", is_inner_nullable, false);
                format!("{name}.map(|v| {inner}).collect()")
            }
            CornucopiaType::Domain { inner, .. } => inner.owning_call(name, is_nullable, false),
            _ => {
                format!("{name}.into()")
            }
        }
    }

    /// Corresponding owned type
    pub(crate) fn own_ty(&self, is_inner_nullable: bool, ctx: &GenCtx) -> String {
        match self {
            CornucopiaType::Simple { rust_name, .. } => (*rust_name).to_string(),
            CornucopiaType::Array { inner, .. } => {
                let own_inner = inner.own_ty(false, ctx);
                if is_inner_nullable {
                    format!("Vec<Option<{own_inner}>>")
                } else {
                    format!("Vec<{own_inner}>")
                }
            }
            CornucopiaType::Domain { inner, .. } => inner.own_ty(false, ctx),
            CornucopiaType::Custom {
                struct_name, pg_ty, ..
            } => ctx.custom_ty_path(pg_ty.schema(), struct_name),
        }
    }

    /// Corresponding borrowed ergonomic parameter type (using traits if possible)
    pub(crate) fn param_ergo_ty(
        &self,
        is_inner_nullable: bool,
        traits: &mut Vec<String>,
        ctx: &GenCtx,
    ) -> String {
        match self {
            CornucopiaType::Simple { pg_ty, .. } => match *pg_ty {
                Type::BYTEA => {
                    traits.push("crate::BytesSql".to_string());
                    idx_char(traits.len())
                }
                Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => {
                    traits.push("crate::StringSql".to_string());
                    idx_char(traits.len())
                }
                Type::JSON | Type::JSONB => {
                    traits.push("crate::JsonSql".to_string());
                    idx_char(traits.len())
                }
                ref ty
                    if (ty.name() == "citext"
                        || ty.name() == "ltree"
                        || ty.name() == "lquery"
                        || ty.name() == "ltxtquery") =>
                {
                    traits.push("crate::StringSql".to_string());
                    idx_char(traits.len())
                }
                _ => self.param_ty(is_inner_nullable, ctx),
            },
            CornucopiaType::Array { inner, .. } => {
                let via_base = inner.via_base().is_some();
                let inner = inner.param_ergo_ty(is_inner_nullable, traits, ctx);
                let inner = if is_inner_nullable {
                    format!("Option<{inner}>")
                } else {
                    inner
                };
                if via_base {
                    traits.push(format!("crate::BaseValues<{inner}>"));
                } else {
                    traits.push(format!("crate::ArraySql<Item = {inner}>"));
                }
                idx_char(traits.len())
            }
            CornucopiaType::Domain { inner, .. } => {
                inner.param_ergo_ty(is_inner_nullable, traits, ctx)
            }
            CornucopiaType::Custom { .. } => self.param_ty(is_inner_nullable, ctx),
        }
    }

    /// Corresponding borrowed parameter type
    pub(crate) fn param_ty(&self, is_inner_nullable: bool, ctx: &GenCtx) -> String {
        match self {
            CornucopiaType::Simple {
                pg_ty,
                borrowed_name,
                ..
            } => {
                // If user explicitly provides a borrowed type, use it
                if borrowed_name.is_some() {
                    return self.brw_ty(is_inner_nullable, true, ctx);
                }
                // Otherwise use default param type based on pg_ty
                match *pg_ty {
                    Type::JSON | Type::JSONB => "&'a serde_json::value::Value".to_string(),
                    _ => self.brw_ty(is_inner_nullable, true, ctx),
                }
            }
            CornucopiaType::Array { inner, .. } => {
                let inner = inner.param_ty(is_inner_nullable, ctx);
                let inner = if is_inner_nullable {
                    format!("Option<{inner}>")
                } else {
                    inner
                };
                // Its more practical for users to use a slice
                format!("&'a [{inner}]")
            }
            CornucopiaType::Domain { inner, .. } => inner.param_ty(false, ctx),
            CornucopiaType::Custom {
                is_params,
                is_copy,
                needs_lifetime,
                pg_ty,
                struct_name,
            } => {
                if !is_copy && !is_params {
                    let path = ctx.custom_ty_path(pg_ty.schema(), struct_name);
                    if *needs_lifetime {
                        format!("{path}Params<'a>")
                    } else {
                        format!("{path}Params")
                    }
                } else {
                    self.brw_ty(is_inner_nullable, true, ctx)
                }
            }
        }
    }

    /// Whether `brw_ty(_, true, _)` actually uses the lifetime it is given, i.e. whether this
    /// type is genuinely borrowed rather than owned. A mapped type with no `borrowed-type` (a
    /// mapped domain, notably) is owned even when it isn't `Copy`, so `is_copy` alone cannot
    /// answer this: it would make a row or composite that is only non-`Copy` because of such a
    /// field declare a lifetime parameter no field uses, which is a hard compile error on the
    /// generated struct (E0392), not just a lint.
    pub(crate) fn brw_uses_lifetime(&self) -> bool {
        match self {
            CornucopiaType::Simple {
                pg_ty,
                rust_name,
                borrowed_name,
                ..
            } => {
                if let Some(borrowed) = borrowed_name {
                    return borrowed.contains('\'');
                }
                match *pg_ty {
                    Type::BYTEA
                    | Type::TEXT
                    | Type::VARCHAR
                    | Type::BPCHAR
                    | Type::NAME
                    | Type::JSON
                    | Type::JSONB => true,
                    ref ty
                        if (ty.name() == "citext"
                            || ty.name() == "ltree"
                            || ty.name() == "lquery"
                            || ty.name() == "ltxtquery") =>
                    {
                        true
                    }
                    _ => matches!(rust_name.as_str(), "String" | "Vec<u8>"),
                }
            }
            // An array is always rendered as `ArrayIterator<'a, _>` or `ArrayIterator<'_, _>`;
            // when it contributes the struct's lifetime, it is genuinely used.
            // An array of a `via-base` mapped domain is read whole and owned.
            CornucopiaType::Array { inner } => inner.via_base().is_none(),
            CornucopiaType::Domain { inner, .. } => inner.brw_uses_lifetime(),
            CornucopiaType::Custom {
                is_copy,
                needs_lifetime,
                ..
            } => !is_copy && *needs_lifetime,
        }
    }

    /// String representing a borrowed rust equivalent of this type. Notably, if
    /// a Rust equivalent is a String or a Vec<T>, it will return a &str and a &[T] respectively.
    pub(crate) fn brw_ty(
        &self,
        is_inner_nullable: bool,
        has_lifetime: bool,
        ctx: &GenCtx,
    ) -> String {
        let lifetime = if has_lifetime { "'a" } else { "" };
        match self {
            CornucopiaType::Simple {
                pg_ty,
                rust_name,
                borrowed_name,
                ..
            } => {
                // If user explicitly provides a borrowed type, use it
                if let Some(borrowed) = borrowed_name {
                    return borrowed.clone();
                }
                // Otherwise use default borrowed type based on pg_ty
                match *pg_ty {
                    Type::BYTEA => format!("&{lifetime} [u8]"),
                    Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => {
                        format!("&{lifetime} str")
                    }
                    Type::JSON | Type::JSONB => {
                        format!("postgres_types::Json<&{lifetime} serde_json::value::RawValue>")
                    }
                    ref ty
                        if (ty.name() == "citext"
                            || ty.name() == "ltree"
                            || ty.name() == "lquery"
                            || ty.name() == "ltxtquery") =>
                    {
                        format!("&{lifetime} str")
                    }
                    _ => match rust_name.as_str() {
                        "String" => format!("&{lifetime} str"),
                        "Vec<u8>" => format!("&{lifetime} [u8]"),
                        _ => rust_name.to_string(),
                    },
                }
            }
            CornucopiaType::Array { inner, .. } if inner.via_base().is_some() => {
                self.own_ty(is_inner_nullable, ctx)
            }
            CornucopiaType::Array { inner, .. } => {
                let inner = inner.brw_ty(is_inner_nullable, has_lifetime, ctx);
                let inner = if is_inner_nullable {
                    format!("Option<{inner}>")
                } else {
                    inner
                };
                // Its more practical for users to use a slice
                let lifetime = if has_lifetime { lifetime } else { "'_" };
                format!("crate::ArrayIterator<{lifetime}, {inner}>")
            }
            CornucopiaType::Domain { inner, .. } => inner.brw_ty(false, has_lifetime, ctx),
            CornucopiaType::Custom {
                is_copy,
                needs_lifetime,
                pg_ty,
                struct_name,
                ..
            } => {
                let path = ctx.custom_ty_path(pg_ty.schema(), struct_name);
                if *is_copy {
                    path
                } else if *needs_lifetime {
                    format!("{path}Borrowed<{lifetime}>")
                } else {
                    format!("{path}Borrowed")
                }
            }
        }
    }
}

/// Data structure holding all types known to this particular run of Cornucopia.
#[derive(Debug, Clone)]
pub(crate) struct TypeRegistrar {
    pub types: IndexMap<(String, String), Rc<CornucopiaType>>,
    pub dependency_analysis: DependencyAnalysis,
    /// Domains used through a `col: domain_name` row override, keyed by domain name. Each
    /// one needs a row-decode wrapper generated in `types.rs`; see `domain_row_wrapper_name`.
    pub domain_row_overrides: IndexMap<String, String>,
    config: Config,
}

impl TypeRegistrar {
    pub(crate) fn new(config: Config) -> Self {
        Self {
            types: IndexMap::default(),
            dependency_analysis: DependencyAnalysis::default(),
            domain_row_overrides: IndexMap::default(),
            config,
        }
    }

    /// Returns the type mapping for a specific type
    pub(crate) fn get_type_mapping(&self, ty: &Type) -> Option<&TypeMapping> {
        self.config.get_type_mapping(ty)
    }

    /// Resolves a `col: domain_name` row override into the `CornucopiaType` its field should
    /// use and the `FromSql` wrapper to read it through. A plain mapping needs a row-decode
    /// wrapper generated, which this records. A `via-base` mapping reads through
    /// `crate::FromBase`.
    ///
    /// `col_ty` is the type PostgreSQL actually reported for the column (always the domain's
    /// base type, per the `types.domains` doc comment): see `resolve_row_domain_override` for
    /// what is checked.
    pub(crate) fn resolve_row_domain_override(
        &mut self,
        client: &tokio_postgres::Client,
        domain_name: &str,
        col_ty: &Type,
    ) -> Result<(Rc<CornucopiaType>, String), Error> {
        let ty = self::row_domain_override_type(client, &self.config, domain_name, col_ty)?;
        if let Some(wrapper) = ty.base_row_wrapper(false) {
            return Ok((Rc::new(ty), wrapper));
        }
        let CornucopiaType::Simple { rust_name, .. } = &ty else {
            unreachable!("resolve_row_domain_override always returns CornucopiaType::Simple")
        };
        self.domain_row_overrides
            .entry(domain_name.to_string())
            .or_insert_with(|| rust_name.clone());
        let wrapper = format!("crate::types::{}", domain_row_wrapper_name(domain_name));
        Ok((Rc::new(ty), wrapper))
    }

    fn resolve_type(
        &mut self,
        ty: &Type,
        name: &str,
        query_name: &Span<String>,
        module_info: &ModuleInfo,
        default_is_copy: bool,
        default_is_params: bool,
    ) -> Result<&Rc<CornucopiaType>, Error> {
        fn custom(
            ty: &Type,
            is_copy: bool,
            is_params: bool,
            needs_lifetime: bool,
        ) -> CornucopiaType {
            let rust_ty_name = ty.name().to_upper_camel_case();
            CornucopiaType::Custom {
                pg_ty: ty.clone(),
                struct_name: rust_ty_name,
                is_copy,
                is_params,
                needs_lifetime,
            }
        }

        fn domain(ty: &Type, inner: Rc<CornucopiaType>) -> CornucopiaType {
            CornucopiaType::Domain {
                pg_ty: ty.clone(),
                inner,
            }
        }

        Ok(match ty.kind() {
            Kind::Enum(_) => self.insert(ty, || custom(ty, true, true, false)),
            Kind::Array(inner_ty) => {
                let inner = self
                    .register(name, inner_ty, query_name, module_info)?
                    .clone();
                self.insert(ty, || CornucopiaType::Array {
                    inner: inner.clone(),
                })
            }
            Kind::Domain(inner_ty) => {
                let inner = self
                    .register(name, inner_ty, query_name, module_info)?
                    .clone();
                self.insert(ty, || domain(ty, inner.clone()))
            }
            Kind::Composite(composite_fields) => {
                let mut is_copy = default_is_copy;
                let mut is_params = default_is_params;
                let mut needs_lifetime = false;
                for field in composite_fields {
                    let field_ty = self.register(name, field.type_(), query_name, module_info)?;
                    if let CornucopiaType::Array { inner } = field_ty.as_ref()
                        && inner.via_base().is_some()
                    {
                        return Err(Error::ViaBaseArrayInComposite {
                            name: inner.pg_ty().name().to_string(),
                        });
                    }
                    is_copy &= field_ty.is_copy();
                    is_params &= field_ty.is_params();
                    needs_lifetime |= field_ty.brw_uses_lifetime();
                }
                self.insert(ty, || custom(ty, is_copy, is_params, needs_lifetime))
            }
            Kind::Simple => {
                let Some((rust_name, is_copy)) = simple_rust_type(ty) else {
                    return Err(Error::UnsupportedPostgresType {
                        src: module_info.clone().into(),
                        query: query_name.span,
                        col_name: name.to_string(),
                        col_ty: ty.to_string(),
                    });
                };
                self.insert(ty, || CornucopiaType::Simple {
                    pg_ty: ty.clone(),
                    rust_name: rust_name.to_string(),
                    borrowed_name: None,
                    is_copy,
                    via_base: None,
                })
            }
            _ => {
                return Err(Error::UnsupportedPostgresType {
                    src: module_info.clone().into(),
                    query: query_name.span,
                    col_name: name.to_string(),
                    col_ty: ty.to_string(),
                });
            }
        })
    }

    pub(crate) fn register(
        &mut self,
        name: &str,
        ty: &Type,
        query_name: &Span<String>,
        module_info: &ModuleInfo,
    ) -> Result<&Rc<CornucopiaType>, Error> {
        self.dependency_analysis.analyse(ty);

        if let Some(idx) = self.types.get_index_of(&SchemaKey::from(ty)) {
            return Ok(&self.types[idx]);
        }

        // check if there's a user-defined mapping first
        let mapping_result = if let Some(mapping) = self.config.get_type_mapping(ty) {
            match mapping {
                TypeMapping::Simple(name) => Some((name.to_string(), None, true, None)),
                TypeMapping::Detailed {
                    rust_type,
                    borrowed_type,
                    is_copy,
                    ..
                } => Some((rust_type.to_string(), borrowed_type.clone(), *is_copy, None)),
            }
        } else if let Kind::Domain(_) = ty.kind() {
            // A domain-specific mapping overrides the default of transparently falling
            // back to the base type. A plain mapping is used as-is (not wrapped), so it has
            // to accept the domain itself; see the `types.domains` doc comment.
            match self.config.types.domains.get(ty.name()) {
                Some(mapping) => Some((
                    mapping.rust_type.clone(),
                    None,
                    false,
                    via_base_of(ty, mapping)?,
                )),
                None => None,
            }
        } else {
            None
        };

        if let Some((rust_name, borrowed_name, is_copy, via_base)) = mapping_result {
            return Ok(self.insert(ty, || CornucopiaType::Simple {
                pg_ty: ty.clone(),
                rust_name,
                borrowed_name,
                is_copy,
                via_base,
            }));
        }

        self.resolve_type(ty, name, query_name, module_info, true, true)
    }

    pub(crate) fn ref_of(&self, ty: &Type) -> Rc<CornucopiaType> {
        self.types
            .get(&SchemaKey::from(ty))
            .expect("type must already be registered")
            .clone()
    }

    fn insert(&mut self, ty: &Type, call: impl FnOnce() -> CornucopiaType) -> &Rc<CornucopiaType> {
        let index = match self
            .types
            .entry((ty.schema().to_owned(), ty.name().to_owned()))
        {
            Entry::Occupied(o) => o.index(),
            Entry::Vacant(v) => {
                let index = v.index();
                v.insert(Rc::new(call()));
                index
            }
        };
        &self.types[index]
    }
}

impl std::ops::Index<&Type> for TypeRegistrar {
    type Output = Rc<CornucopiaType>;

    fn index(&self, index: &Type) -> &Self::Output {
        &self.types[&SchemaKey::from(index)]
    }
}

/// Checks that every domain named in `types.domains` exists in the schema. Domains that are
/// never referenced by a query are otherwise never looked at, so this cannot rely on type
/// registration alone and queries `pg_type` directly.
pub(crate) fn validate_domain_mappings(
    client: &tokio_postgres::Client,
    config: &Config,
) -> Result<(), Error> {
    if config.types.domains.is_empty() {
        return Ok(());
    }

    let rows = futures::executor::block_on(
        client.query("SELECT typname FROM pg_type WHERE typtype = 'd'", &[]),
    )?;
    let known_domains: std::collections::HashSet<String> =
        rows.iter().map(|row| row.get::<_, String>(0)).collect();

    for name in config.types.domains.keys() {
        if !known_domains.contains(name) {
            return Err(Error::UnknownDomain { name: name.clone() });
        }
    }

    Ok(())
}

/// Resolves the [`CornucopiaType`] a `col: domain_name` row override produces for `col_ty`,
/// the type PostgreSQL actually reported for that result column.
///
/// A result column of domain type is always reported as its base type (see the `types.domains`
/// doc comment), so this is the only way to recover the domain: the caller states it, and this
/// checks the statement against the schema. Two things can go wrong: the named domain has no
/// `types.domains` mapping, or `col_ty` isn't actually that domain's base type (a stale
/// annotation after the column's type changed).
fn row_domain_override_type(
    client: &tokio_postgres::Client,
    config: &Config,
    domain_name: &str,
    col_ty: &Type,
) -> Result<CornucopiaType, Error> {
    let Some(mapping) = config.types.domains.get(domain_name) else {
        return Err(Error::DomainOverrideNotMapped {
            name: domain_name.to_string(),
        });
    };

    let quoted = domain_name.replace('"', "\"\"");
    let stmt = futures::executor::block_on(client.prepare(&format!("SELECT $1::\"{quoted}\"")))?;
    let domain_ty = stmt.params()[0].clone();
    let base = match domain_ty.kind() {
        Kind::Domain(base) => base,
        // `types.domains` is already validated against the schema, so a name found there
        // that isn't actually a domain would be a Cornucopia bug, not a user error.
        _ => unreachable!("`{domain_name}` is validated to be a domain"),
    };

    if base.name() != col_ty.name() || base.schema() != col_ty.schema() {
        return Err(Error::DomainOverrideBaseMismatch {
            domain: domain_name.to_string(),
            expected_base: base.name().to_string(),
            actual: col_ty.name().to_string(),
        });
    }

    Ok(CornucopiaType::Simple {
        // Keep the real domain `Type` (`Kind::Domain`, not `col_ty`'s base kind) so the
        // `Type::TEXT`/`BYTEA`/etc special cases in `brw_ty`/`is_ref` don't fire for it: those
        // key off `pg_ty` alone and would otherwise force e.g. `&str` regardless of `rust_name`.
        via_base: via_base_of(&domain_ty, mapping)?,
        pg_ty: domain_ty,
        rust_name: mapping.rust_type.clone(),
        borrowed_name: None,
        is_copy: false,
    })
}

/// The base conversion of `domain` when `mapping` asks for one.
fn via_base_of(domain: &Type, mapping: &DomainMapping) -> Result<Option<BaseConversion>, Error> {
    if !mapping.via_base {
        return Ok(None);
    }
    let Kind::Domain(base) = domain.kind() else {
        unreachable!("`{}` is validated to be a domain", domain.name())
    };
    BaseConversion::of(base)
        .map(Some)
        .ok_or_else(|| Error::ViaBaseUnsupportedBase {
            name: domain.name().to_string(),
            base: base.name().to_string(),
        })
}

/// Name of the `FromSql` wrapper generated in `types.rs` for a domain used through a row
/// override. It reinterprets the reported (base) type as the domain, then defers to the
/// mapped Rust type's own `FromSql`, exactly as a parameter or composite field would see it.
pub(crate) fn domain_row_wrapper_name(domain: &str) -> String {
    format!("{}RowValue", domain.to_upper_camel_case())
}

pub(crate) mod error {
    use std::sync::Arc;

    use miette::{Diagnostic, NamedSource, SourceSpan};
    use thiserror::Error as ThisError;

    #[derive(Debug, ThisError, Diagnostic)]
    #[error("Couldn't register SQL type.")]
    pub enum Error {
        Db(#[from] tokio_postgres::Error),
        UnsupportedPostgresType {
            #[source_code]
            src: NamedSource<Arc<String>>,
            #[label("this query contains an unsupported type (name: {col_name}, type: {col_ty})")]
            query: SourceSpan,
            col_name: String,
            col_ty: String,
        },
        #[error("unknown domain `{name}` in `types.domains`: no such domain exists in the schema")]
        UnknownDomain {
            name: String,
        },
        #[error("domain `{name}` named in a row override has no `types.domains` mapping")]
        DomainOverrideNotMapped {
            name: String,
        },
        #[error(
            "row override names domain `{domain}`, whose base type is `{expected_base}`, but the column's reported type is `{actual}`"
        )]
        DomainOverrideBaseMismatch {
            domain: String,
            expected_base: String,
            actual: String,
        },
        #[error(
            "domain `{name}` is mapped `via-base`, but its base type `{base}` has no plain borrowed and owned Rust form to convert through"
        )]
        ViaBaseUnsupportedBase {
            name: String,
            base: String,
        },
        #[error(
            "domain `{name}` is mapped `via-base`, which arrays of it do not support in a composite"
        )]
        ViaBaseArrayInComposite {
            name: String,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::codegen::{GenCtx, ModCtx};

    fn dummy_span(value: &str) -> Span<String> {
        Span {
            span: (0..0).into(),
            value: value.to_string(),
        }
    }

    fn dummy_module_info() -> ModuleInfo {
        ModuleInfo {
            path: "test.sql".into(),
            name: "test".to_string(),
            full_module_path: "test".to_string(),
            content: Arc::new(String::new()),
        }
    }

    /// An unmapped domain has to be transparently resolved to its base type: this is what
    /// lets an unmapped domain-typed parameter work without an explicit SQL cast, and a
    /// domain-typed column read back as the base Rust type.
    #[test]
    fn unmapped_domain_falls_back_to_its_base_type() {
        let mut registrar = TypeRegistrar::new(Config::default());
        let domain = Type::new(
            "my_domain".to_string(),
            100_000,
            Kind::Domain(Type::TEXT),
            "public".to_string(),
        );

        let ty = registrar
            .register("col", &domain, &dummy_span("q"), &dummy_module_info())
            .unwrap()
            .clone();

        assert!(matches!(&*ty, CornucopiaType::Domain { .. }));
        assert_eq!(
            ty.own_ty(false, &GenCtx::new(ModCtx::Types, true)),
            "String"
        );
        // The `Domain` wrapper is what lets the value be sent without a `::text` cast.
        assert_eq!(ty.sql_wrapped("value"), "&crate::Domain(value)");
    }

    /// A domain named in `types.domains` bypasses the base-type fallback entirely: the
    /// mapped type is used as-is, unwrapped, so it must accept the domain itself.
    #[test]
    fn mapped_domain_uses_the_configured_rust_type() {
        let config = Config::builder()
            .add_domain_mapping("iccid", "vibe_sim::Iccid")
            .build();
        let mut registrar = TypeRegistrar::new(config);
        let domain = Type::new(
            "iccid".to_string(),
            100_001,
            Kind::Domain(Type::TEXT),
            "public".to_string(),
        );

        let ty = registrar
            .register("iccid", &domain, &dummy_span("q"), &dummy_module_info())
            .unwrap()
            .clone();

        assert!(matches!(&*ty, CornucopiaType::Simple { .. }));
        assert_eq!(
            ty.own_ty(false, &GenCtx::new(ModCtx::Types, true)),
            "vibe_sim::Iccid"
        );
        assert!(!ty.is_copy());
        assert_eq!(ty.sql_wrapped("value"), "value");
    }

    fn register_via_base(base: Type) -> Result<Rc<CornucopiaType>, Error> {
        let config = Config::builder()
            .add_domain_mapping_via_base("imsi", "vibe_sim::Imsi")
            .build();
        let mut registrar = TypeRegistrar::new(config);
        let domain = Type::new(
            "imsi".to_string(),
            100_004,
            Kind::Domain(base),
            "public".to_string(),
        );
        registrar
            .register("imsi", &domain, &dummy_span("q"), &dummy_module_info())
            .cloned()
    }

    /// A `via-base` mapping keeps the mapped type in the generated API, and crosses to
    /// PostgreSQL through the base type's borrowed and owned forms.
    #[test]
    fn via_base_domain_converts_through_its_base_type() {
        let ty = register_via_base(Type::TEXT).unwrap();

        assert_eq!(
            ty.own_ty(false, &GenCtx::new(ModCtx::Types, true)),
            "vibe_sim::Imsi"
        );
        assert_eq!(
            ty.sql_wrapped_field("value", false, false),
            "crate::AsBase::<vibe_sim::Imsi, str>::from_ref(value)"
        );
        assert_eq!(
            ty.sql_wrapped_field("value", true, false),
            "crate::NullableAsBase::<vibe_sim::Imsi, str>::from_ref(value)"
        );
        assert_eq!(
            ty.base_row_wrapper(false).as_deref(),
            Some("crate::FromBase<vibe_sim::Imsi, String>")
        );
    }

    #[test]
    fn via_base_array_writes_each_element_through_its_base_type() {
        let inner = register_via_base(Type::TEXT).unwrap();
        let array = CornucopiaType::Array { inner };

        assert_eq!(
            array.sql_wrapped_field("value", false, true),
            "crate::BaseArray::<_, crate::NullableAsBase::<vibe_sim::Imsi, str>>::from_ref(value)"
        );
    }

    #[test]
    fn via_base_array_reads_whole_and_owned() {
        let inner = register_via_base(Type::TEXT).unwrap();
        let array = CornucopiaType::Array { inner };
        let ctx = GenCtx::new(ModCtx::Types, true);

        assert_eq!(
            array.base_row_wrapper(false).as_deref(),
            Some("crate::FromBaseArray<vibe_sim::Imsi, String>")
        );
        assert_eq!(
            array.base_row_wrapper(true).as_deref(),
            Some("crate::NullableFromBaseArray<vibe_sim::Imsi, String>")
        );
        assert_eq!(
            array.brw_ty(true, true, &ctx),
            "Vec<Option<vibe_sim::Imsi>>"
        );
        assert!(!array.brw_uses_lifetime());
        assert_eq!(array.owning_call("value", true, true), "value");
    }

    #[test]
    fn via_base_over_bytea_and_copy_types_picks_their_forms() {
        let bytes = register_via_base(Type::BYTEA).unwrap();
        let number = register_via_base(Type::INT2).unwrap();

        assert_eq!(
            bytes
                .via_base()
                .map(|b| (b.borrowed.as_str(), b.owned.as_str())),
            Some(("[u8]", "Vec<u8>"))
        );
        assert_eq!(
            number
                .via_base()
                .map(|b| (b.borrowed.as_str(), b.owned.as_str())),
            Some(("i16", "i16"))
        );
    }

    #[test]
    fn via_base_over_json_is_refused() {
        let refused = register_via_base(Type::JSONB);

        assert!(matches!(
            refused,
            Err(Error::ViaBaseUnsupportedBase { ref name, ref base })
                if name == "imsi" && base == "jsonb"
        ));
    }

    /// Mapping one domain must not affect an unrelated, unmapped one.
    #[test]
    fn domain_mapping_does_not_affect_other_domains() {
        let config = Config::builder()
            .add_domain_mapping("iccid", "vibe_sim::Iccid")
            .build();
        let mut registrar = TypeRegistrar::new(config);
        let domain = Type::new(
            "my_domain".to_string(),
            100_002,
            Kind::Domain(Type::TEXT),
            "public".to_string(),
        );

        let ty = registrar
            .register("col", &domain, &dummy_span("q"), &dummy_module_info())
            .unwrap()
            .clone();

        assert!(matches!(&*ty, CornucopiaType::Domain { .. }));
    }

    #[test]
    fn domain_row_wrapper_name_upper_camel_cases_the_domain() {
        assert_eq!(domain_row_wrapper_name("iccid"), "IccidRowValue");
        assert_eq!(domain_row_wrapper_name("sim_note"), "SimNoteRowValue");
    }

    /// A mapped domain (or any `types.mapping` entry with no `borrowed-type`) is not `Copy`,
    /// but it is also not borrowed: a row or composite whose only non-`Copy` field is one of
    /// these must not declare an unused lifetime parameter (a hard compile error, not a lint).
    #[test]
    fn mapped_type_without_borrowed_form_does_not_need_a_lifetime() {
        let mapped = CornucopiaType::Simple {
            pg_ty: Type::new(
                "iccid".to_string(),
                100_003,
                Kind::Domain(Type::TEXT),
                "public".to_string(),
            ),
            rust_name: "vibe_sim::Iccid".to_string(),
            borrowed_name: None,
            is_copy: false,
            via_base: None,
        };
        assert!(!mapped.is_copy());
        assert!(!mapped.brw_uses_lifetime());
    }

    #[test]
    fn base_text_type_needs_a_lifetime() {
        let text = CornucopiaType::Simple {
            pg_ty: Type::TEXT,
            rust_name: "String".to_string(),
            borrowed_name: None,
            is_copy: false,
            via_base: None,
        };
        assert!(text.brw_uses_lifetime());
    }

    #[test]
    fn explicit_borrowed_type_with_a_lifetime_needs_one() {
        let mapped = CornucopiaType::Simple {
            pg_ty: Type::VARCHAR,
            rust_name: "db_types::CustomString".to_string(),
            borrowed_name: Some("db_types::CustomStringRef<'a>".to_string()),
            is_copy: false,
            via_base: None,
        };
        assert!(mapped.brw_uses_lifetime());
    }

    /// Params-position params structs use `is_ref`, not `brw_uses_lifetime` directly, but the
    /// two must agree for a mapped type: `param_ergo_ty`'s fallback for it is `param_ty`, which
    /// renders identically to `brw_ty` for this shape.
    #[test]
    fn mapped_type_is_ref_agrees_with_brw_uses_lifetime() {
        let mapped = CornucopiaType::Simple {
            pg_ty: Type::new(
                "iccid".to_string(),
                100_004,
                Kind::Domain(Type::TEXT),
                "public".to_string(),
            ),
            rust_name: "vibe_sim::Iccid".to_string(),
            borrowed_name: None,
            is_copy: false,
            via_base: None,
        };
        assert!(!mapped.is_ref());
    }

    /// A composite whose own `Borrowed`/`Params` struct has no lifetime (e.g. its only
    /// non-`Copy` field is a mapped domain) must not be referenced elsewhere as
    /// `{struct}Borrowed<'a>`/`{struct}Params<'a>` either: that would be a different compile
    /// error (E0107, wrong number of generic arguments), not just an unused one.
    #[test]
    fn custom_type_without_lifetime_renders_without_generic_argument() {
        let ctx = GenCtx::new(ModCtx::Queries, true);
        let sim_ref = CornucopiaType::Custom {
            pg_ty: Type::new(
                "sim_ref".to_string(),
                100_005,
                Kind::Pseudo,
                "public".to_string(),
            ),
            struct_name: "SimRef".to_string(),
            is_copy: false,
            is_params: true,
            needs_lifetime: false,
        };
        assert!(!sim_ref.is_ref());
        assert_eq!(
            sim_ref.brw_ty(false, true, &ctx),
            "crate::types::SimRefBorrowed"
        );
    }

    #[test]
    fn custom_type_with_lifetime_renders_with_generic_argument() {
        let ctx = GenCtx::new(ModCtx::Queries, true);
        let named_composite = CornucopiaType::Custom {
            pg_ty: Type::new(
                "named_composite".to_string(),
                100_006,
                Kind::Pseudo,
                "public".to_string(),
            ),
            struct_name: "NamedComposite".to_string(),
            is_copy: false,
            is_params: true,
            needs_lifetime: true,
        };
        assert!(named_composite.is_ref());
        assert_eq!(
            named_composite.brw_ty(false, true, &ctx),
            "crate::types::NamedCompositeBorrowed<'a>"
        );
    }
}
