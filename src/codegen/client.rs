use proc_macro2::TokenStream;
use quote::quote;

use super::{DependencyAnalysis, vfs::Vfs};
use crate::config::Config;

/// The `shared-runtime` crate as a Rust path, when one is configured.
pub(crate) fn shared_runtime_path(config: &Config) -> Option<syn::Path> {
    config.shared_runtime.as_deref().map(|name| {
        syn::parse_str(&name.replace('-', "_"))
            .expect("`shared-runtime` should be a valid crate name")
    })
}

/// Re-exports of the postgres crates, at the root of the crate holding the
/// client scaffold.
fn db_imports(config: &Config) -> proc_macro2::TokenStream {
    if !config.r#async {
        return quote! {
            pub use postgres;
            pub use postgres::fallible_iterator;
        };
    }

    // Async-only crates don't depend on the sync `postgres` crate at all,
    // so `tokio_postgres` is re-exported whichever features are enabled.
    if !config.sync {
        return quote! {
            #[cfg(feature = "deadpool")]
            pub use deadpool_postgres;

            pub use tokio_postgres;
            pub use tokio_postgres::fallible_iterator;
        };
    }

    // `wasm-async` only exists to turn on `tokio-postgres/js`, so it selects the
    // async client just like `deadpool` does. Without it, `deadpool` alone decides.
    let is_tokio = if config.wasm_features {
        quote!(any(feature = "deadpool", feature = "wasm-async"))
    } else {
        quote!(feature = "deadpool")
    };

    quote! {
        #[cfg(feature = "deadpool")]
        pub use deadpool_postgres;

        #[cfg(#is_tokio)]
        pub use tokio_postgres;
        #[cfg(#is_tokio)]
        pub use tokio_postgres::fallible_iterator;

        #[cfg(not(#is_tokio))]
        pub use postgres;
        #[cfg(not(#is_tokio))]
        pub use postgres::fallible_iterator;
    }
}

pub(crate) fn gen_lib(
    dependency_analysis: &DependencyAnalysis,
    config: &Config,
) -> proc_macro2::TokenStream {
    let query_modules = quote! {
        #[allow(clippy::all, clippy::pedantic)]
        #[allow(unused_variables)]
        #[allow(unused_imports)]
        #[allow(dead_code)]
        pub mod types;

        #[allow(clippy::all, clippy::pedantic)]
        #[allow(unused_variables)]
        #[allow(unused_imports)]
        #[allow(dead_code)]
        pub mod queries;
    };

    let runtime = shared_runtime_path(config);

    let scaffold = match &runtime {
        // The scaffold lives in another crate, but the generated code and its
        // users still reach it through `crate::`, so re-export it as-is.
        Some(runtime) => quote! {
            pub use #runtime::client;

            pub use #runtime::ArrayIterator;
            pub use #runtime::{Domain, DomainArray};
            pub use #runtime::{
                AsBase, BaseArray, FromBase, FromBaseArray, IntoBase, NullableAsBase, NullableBaseArray,
                NullableFromBaseArray, NullableIntoBase,
            };
            pub use #runtime::{ArraySql, BaseValues, BytesSql, IterSql, StringSql};
        },
        None => quote! {
            pub mod client;

            mod array_iterator;
            mod domain;
            mod type_traits;
            mod utils;

            pub use array_iterator::ArrayIterator;
            pub use domain::{Domain, DomainArray};
            pub use domain::{
                AsBase, BaseArray, FromBase, FromBaseArray, IntoBase, NullableAsBase, NullableBaseArray,
                NullableFromBaseArray, NullableIntoBase,
            };
            pub use type_traits::{ArraySql, BaseValues, BytesSql, IterSql, StringSql};
        },
    };

    let db_imports = db_imports(config);

    let json_imports = if dependency_analysis.json {
        match &runtime {
            Some(runtime) => quote! {
                pub use #runtime::JsonSql;
            },
            None => quote! {
                pub use type_traits::JsonSql;
            },
        }
    } else {
        quote!()
    };

    quote! {
        #query_modules
        #scaffold
        #db_imports
        #json_imports
    }
}

/// Root of the shared runtime crate. It holds nothing but the scaffold, so it
/// has no `types` or `queries` module.
pub(crate) fn gen_runtime_lib(config: &Config) -> proc_macro2::TokenStream {
    let base_tokens = quote! {
        pub mod client;

        mod array_iterator;
        mod domain;
        mod type_traits;
        mod utils;

        pub use array_iterator::ArrayIterator;
        pub use domain::{Domain, DomainArray};
        pub use domain::{
            AsBase, BaseArray, FromBase, FromBaseArray, IntoBase, NullableAsBase, NullableBaseArray,
            NullableFromBaseArray, NullableIntoBase,
        };
        pub use type_traits::{ArraySql, BaseValues, BytesSql, IterSql, JsonSql, StringSql};
    };

    let db_imports = db_imports(config);

    quote! {
        #base_tokens
        #db_imports
    }
}

pub(crate) fn gen_clients(
    vfs: &mut Vfs,
    dependency_analysis: &DependencyAnalysis,
    config: &Config,
) {
    // The scaffold is provided by the shared runtime crate instead
    if config.shared_runtime.is_some() {
        return;
    }

    // Generate common files
    vfs.add("src/utils.rs", core_utils());
    vfs.add("src/domain.rs", core_domain());
    vfs.add("src/array_iterator.rs", core_array());
    vfs.add("src/type_traits.rs", core_type_traits(dependency_analysis));
    if config.sync {
        vfs.add("src/client/sync.rs", sync());
        vfs.add("src/client/sync/generic_client.rs", sync_generic_client());
    }
    if config.r#async {
        vfs.add("src/client/async_.rs", async_());
        vfs.add(
            "src/client/async_/generic_client.rs",
            async_generic_client(),
        );
        vfs.add("src/client/async_/deadpool.rs", async_deadpool());
    }
    vfs.add("src/client.rs", client(config))
}

pub(crate) fn gen_runtime_clients(vfs: &mut Vfs, config: &Config) {
    let dependency_analysis = DependencyAnalysis::runtime();

    vfs.add("src/utils.rs", core_utils());
    vfs.add("src/domain.rs", core_domain());
    vfs.add("src/array_iterator.rs", core_array());
    vfs.add("src/type_traits.rs", core_type_traits(&dependency_analysis));
    if config.sync {
        vfs.add("src/client/sync.rs", sync());
        vfs.add("src/client/sync/generic_client.rs", sync_generic_client());
    }
    if config.r#async {
        vfs.add("src/client/async_.rs", async_());
        vfs.add(
            "src/client/async_/generic_client.rs",
            async_generic_client(),
        );
        vfs.add("src/client/async_/deadpool.rs", async_deadpool());
    }
    vfs.add("src/client.rs", runtime_client(config))
}

pub fn client(config: &Config) -> proc_macro2::TokenStream {
    match (config.r#async, config.sync) {
        (true, false) => quote! {
            pub(crate) mod async_;
            pub use async_::*;
        },
        (false, true) => quote! {
            pub(crate) mod sync;
            pub use sync::*;
        },
        _ => quote! {
            pub mod sync;
            pub mod async_;
        },
    }
}

/// Unlike a generated crate, the runtime crate always exposes both client
/// modules publicly: the crates depending on it name `client::sync` and
/// `client::async_` in their query code.
pub fn runtime_client(config: &Config) -> proc_macro2::TokenStream {
    match (config.r#async, config.sync) {
        (true, false) => quote! {
            pub mod async_;
            pub use async_::*;
        },
        (false, true) => quote! {
            pub mod sync;
            pub use sync::*;
        },
        _ => quote! {
            pub mod sync;
            pub mod async_;
        },
    }
}

pub fn core_utils() -> proc_macro2::TokenStream {
    quote! {
        use postgres_types::{Kind, Type};

        pub fn escape_domain(ty: &Type) -> &Type {
            match ty.kind() {
                Kind::Domain(ty) => ty,
                _ => ty,
            }
        }
    }
}

pub fn core_domain() -> proc_macro2::TokenStream {
    quote! {
        use postgres_protocol::types::{array_to_sql, ArrayDimension};
        use postgres_types::{private::BytesMut, FromSql, IsNull, Kind, ToSql, Type};
        use std::{
            error::Error,
            fmt::{Debug, Formatter},
            marker::PhantomData,
        };

        use super::{
            type_traits::{ArraySql, BaseValues},
            utils::escape_domain,
        };

        /// Writes a value of a `via-base` mapped domain as the domain's base type `B`, lent
        /// through `AsRef<B>`. Made from a reference, so a query can hold it as long as
        /// the value it wraps.
        #[repr(transparent)]
        pub struct AsBase<T, B: ?Sized>(PhantomData<fn() -> *const B>, T);

        /// [`AsBase`] for a nullable value.
        #[repr(transparent)]
        pub struct NullableAsBase<T, B: ?Sized>(PhantomData<fn() -> *const B>, Option<T>);

        /// Writes a value of a `via-base` mapped domain as the domain's `Copy` base type
        /// `B`, made through `From<&T>`.
        #[repr(transparent)]
        pub struct IntoBase<T, B>(PhantomData<fn() -> B>, T);

        /// [`IntoBase`] for a nullable value.
        #[repr(transparent)]
        pub struct NullableIntoBase<T, B>(PhantomData<fn() -> B>, Option<T>);

        // Each wrapper is `repr(transparent)` over what it is made from.
        macro_rules! from_ref {
            ($inner:ty) => {
                pub fn from_ref(value: &$inner) -> &Self {
                    unsafe { &*std::ptr::from_ref(value).cast::<Self>() }
                }
            };
        }

        impl<T: AsRef<B>, B: ?Sized> AsBase<T, B> {
            from_ref!(T);
        }

        impl<T: AsRef<B>, B: ?Sized> NullableAsBase<T, B> {
            from_ref!(Option<T>);
        }

        impl<T, B: for<'b> From<&'b T>> IntoBase<T, B> {
            from_ref!(T);
        }

        impl<T, B: for<'b> From<&'b T>> NullableIntoBase<T, B> {
            from_ref!(Option<T>);
        }

        impl<T: AsRef<B>, B: Debug + ?Sized> Debug for AsBase<T, B> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("AsBase").field(&self.1.as_ref()).finish()
            }
        }

        impl<T: AsRef<B>, B: Debug + ?Sized> Debug for NullableAsBase<T, B> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("NullableAsBase")
                    .field(&self.1.as_ref().map(AsRef::as_ref))
                    .finish()
            }
        }

        impl<T, B: for<'b> From<&'b T> + Debug> Debug for IntoBase<T, B> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("IntoBase").field(&B::from(&self.1)).finish()
            }
        }

        impl<T, B: for<'b> From<&'b T> + Debug> Debug for NullableIntoBase<T, B> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("NullableIntoBase")
                    .field(&self.1.as_ref().map(B::from))
                    .finish()
            }
        }

        impl<T, B> ToSql for AsBase<T, B>
        where
            T: AsRef<B> + Sync,
            B: Debug + Sync + ?Sized + 'static,
            for<'b> &'b B: ToSql,
        {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                ToSql::to_sql(&self.1.as_ref(), escape_domain(ty), out)
            }

            fn accepts(ty: &Type) -> bool {
                <&'static B as ToSql>::accepts(escape_domain(ty))
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        impl<T, B> ToSql for NullableAsBase<T, B>
        where
            T: AsRef<B> + Sync,
            B: Debug + Sync + ?Sized + 'static,
            for<'b> &'b B: ToSql,
        {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                match self.1 {
                    Some(ref value) => AsBase::<T, B>::from_ref(value).to_sql(ty, out),
                    None => Ok(IsNull::Yes),
                }
            }

            fn accepts(ty: &Type) -> bool {
                AsBase::<T, B>::accepts(ty)
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        impl<T, B> ToSql for IntoBase<T, B>
        where
            T: Sync,
            B: for<'b> From<&'b T> + ToSql,
        {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                B::from(&self.1).to_sql(escape_domain(ty), out)
            }

            fn accepts(ty: &Type) -> bool {
                B::accepts(escape_domain(ty))
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        impl<T, B> ToSql for NullableIntoBase<T, B>
        where
            T: Sync,
            B: for<'b> From<&'b T> + ToSql,
        {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                match self.1 {
                    Some(ref value) => IntoBase::<T, B>::from_ref(value).to_sql(ty, out),
                    None => Ok(IsNull::Yes),
                }
            }

            fn accepts(ty: &Type) -> bool {
                IntoBase::<T, B>::accepts(ty)
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        /// A wrapper above, made from a reference to the value it writes.
        pub trait BaseOf {
            type Value;
            fn of(value: &Self::Value) -> &Self;
        }

        impl<T: AsRef<B>, B: ?Sized> BaseOf for AsBase<T, B> {
            type Value = T;
            fn of(value: &T) -> &Self {
                Self::from_ref(value)
            }
        }

        impl<T: AsRef<B>, B: ?Sized> BaseOf for NullableAsBase<T, B> {
            type Value = Option<T>;
            fn of(value: &Option<T>) -> &Self {
                Self::from_ref(value)
            }
        }

        impl<T, B: for<'b> From<&'b T>> BaseOf for IntoBase<T, B> {
            type Value = T;
            fn of(value: &T) -> &Self {
                Self::from_ref(value)
            }
        }

        impl<T, B: for<'b> From<&'b T>> BaseOf for NullableIntoBase<T, B> {
            type Value = Option<T>;
            fn of(value: &Option<T>) -> &Self {
                Self::from_ref(value)
            }
        }

        /// Writes a collection of a `via-base` mapped domain as an array, each element through
        /// the wrapper `E`.
        #[repr(transparent)]
        pub struct BaseArray<A, E>(PhantomData<fn() -> E>, A);

        /// [`BaseArray`] for a nullable array.
        #[repr(transparent)]
        pub struct NullableBaseArray<A, E>(PhantomData<fn() -> E>, Option<A>);

        impl<A, E> BaseArray<A, E> {
            from_ref!(A);
        }

        impl<A, E> NullableBaseArray<A, E> {
            from_ref!(Option<A>);
        }

        impl<A: BaseValues<E::Value>, E: BaseOf + Debug> Debug for BaseArray<A, E> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_list()
                    .entries(self.1.base_values().map(E::of))
                    .finish()
            }
        }

        impl<A: BaseValues<E::Value>, E: BaseOf + Debug> Debug for NullableBaseArray<A, E> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("NullableBaseArray")
                    .field(&self.1.as_ref().map(BaseArray::<A, E>::from_ref))
                    .finish()
            }
        }

        impl<A, E> ToSql for BaseArray<A, E>
        where
            A: BaseValues<E::Value>,
            E: BaseOf + ToSql + Debug,
        {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                escape_domain_to_sql(ty, out, self.1.base_values().map(E::of))
            }

            fn accepts(ty: &Type) -> bool {
                match *ty.kind() {
                    Kind::Array(ref member) => E::accepts(escape_domain(member)),
                    _ => false,
                }
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        impl<A, E> ToSql for NullableBaseArray<A, E>
        where
            A: BaseValues<E::Value>,
            E: BaseOf + ToSql + Debug,
        {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                match self.1 {
                    Some(ref array) => BaseArray::<A, E>::from_ref(array).to_sql(ty, out),
                    None => Ok(IsNull::Yes),
                }
            }

            fn accepts(ty: &Type) -> bool {
                BaseArray::<A, E>::accepts(ty)
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        /// Reads a value of a `via-base` mapped domain from the domain's base type `B`. A
        /// value the mapped type refuses is a decoding error.
        pub struct FromBase<T, B>(pub T, PhantomData<fn() -> B>);

        impl<'a, T, B> FromSql<'a> for FromBase<T, B>
        where
            B: FromSql<'a>,
            T: TryFrom<B>,
            T::Error: Into<Box<dyn Error + Sync + Send>>,
        {
            fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
                let base = B::from_sql(escape_domain(ty), raw)?;
                T::try_from(base)
                    .map(|value| Self(value, PhantomData))
                    .map_err(Into::into)
            }

            fn accepts(ty: &Type) -> bool {
                B::accepts(escape_domain(ty))
            }
        }

        /// Reads an array of a `via-base` mapped domain, converting each element through
        /// [`FromBase`]. An element the mapped type refuses is a decoding error.
        pub struct FromBaseArray<T, B>(pub Vec<T>, PhantomData<fn() -> B>);

        impl<'a, T, B> FromSql<'a> for FromBaseArray<T, B>
        where
            FromBase<T, B>: FromSql<'a>,
        {
            fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
                let elements = Vec::<FromBase<T, B>>::from_sql(ty, raw)?;
                Ok(Self(
                    elements.into_iter().map(|element| element.0).collect(),
                    PhantomData,
                ))
            }

            fn accepts(ty: &Type) -> bool {
                Vec::<FromBase<T, B>>::accepts(ty)
            }
        }

        /// [`FromBaseArray`] for an array with nullable elements.
        pub struct NullableFromBaseArray<T, B>(pub Vec<Option<T>>, PhantomData<fn() -> B>);

        impl<'a, T, B> FromSql<'a> for NullableFromBaseArray<T, B>
        where
            FromBase<T, B>: FromSql<'a>,
        {
            fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
                let elements = Vec::<Option<FromBase<T, B>>>::from_sql(ty, raw)?;
                Ok(Self(
                    elements
                        .into_iter()
                        .map(|element| element.map(|element| element.0))
                        .collect(),
                    PhantomData,
                ))
            }

            fn accepts(ty: &Type) -> bool {
                Vec::<Option<FromBase<T, B>>>::accepts(ty)
            }
        }

        pub struct Domain<T: ToSql>(pub T);

        impl<T: ToSql + Debug> Debug for Domain<T> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("DomainWrapper").field(&self.0).finish()
            }
        }

        impl<T: ToSql> ToSql for Domain<T> {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>>
            where
                Self: Sized,
            {
                postgres_types::ToSql::to_sql(&self.0, escape_domain(ty), out)
            }

            fn accepts(ty: &Type) -> bool
            where
                Self: Sized,
            {
                T::accepts(escape_domain(ty))
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        pub struct DomainArray<'a, T: ToSql + Sync, A: ArraySql<Item = T>>(pub &'a A);

        impl<T: ToSql + Sync, A: ArraySql<Item = T>> Debug for DomainArray<'_, T, A> {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("ArrayDomain").field(&self.0).finish()
            }
        }

        impl<'a, T: ToSql + Sync + 'a, A: ArraySql<Item = T>> ToSql for DomainArray<'a, T, A> {
            fn to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                self.0.escape_domain_to_sql(ty, w)
            }

            fn accepts(ty: &Type) -> bool {
                match *ty.kind() {
                    Kind::Array(ref member) => T::accepts(escape_domain(member)),
                    _ => false,
                }
            }

            fn to_sql_checked(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                postgres_types::__to_sql_checked(self, ty, out)
            }
        }

        pub fn escape_domain_to_sql<T: ToSql>(
            ty: &Type,
            w: &mut BytesMut,
            iter: impl ExactSizeIterator<Item = T>,
        ) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
            let member_type = match *ty.kind() {
                Kind::Array(ref member) => escape_domain(member),
                _ => panic!("expected array type got {ty}"),
            };

            let dimension = ArrayDimension {
                len: downcast(iter.len())?,
                lower_bound: 1,
            };

            array_to_sql(
                Some(dimension),
                member_type.oid(),
                iter,
                |e, w| match Domain(e).to_sql(member_type, w)? {
                    IsNull::No => Ok(postgres_protocol::IsNull::No),
                    IsNull::Yes => Ok(postgres_protocol::IsNull::Yes),
                },
                w,
            )?;
            Ok(IsNull::No)
        }

        fn downcast(len: usize) -> Result<i32, Box<dyn Error + Sync + Send>> {
            if len > i32::MAX as usize {
                Err("value too large to transmit".into())
            } else {
                Ok(len as i32)
            }
        }
    }
}

pub fn core_array() -> proc_macro2::TokenStream {
    quote! {
        use postgres_protocol::types::{array_from_sql, ArrayValues};
        use postgres_types::{FromSql, Kind, Type};
        use std::fmt::Debug;
        use std::marker::PhantomData;

        use super::fallible_iterator::FallibleIterator;
        use super::utils::escape_domain;

        /// Iterator over the items in a PostgreSQL array. You only need this if you are
        /// working with custom zero-cost type mapping of rows containing PostgreSQL arrays.
        pub struct ArrayIterator<'a, T: FromSql<'a>> {
            values: ArrayValues<'a>,
            ty: Type,
            _type: PhantomData<T>,
        }

        impl<'a, T: FromSql<'a>> Debug for ArrayIterator<'a, T> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct("ArrayIterator")
                    .field("values", &"[T]")
                    .field("ty", &self.ty)
                    .field("_type", &self._type)
                    .finish()
            }
        }

        impl<'a, T: FromSql<'a>> Iterator for ArrayIterator<'a, T> {
            type Item = T;

            fn next(&mut self) -> Option<Self::Item> {
                self.values
                    .next()
                    .unwrap()
                    .map(|raw| T::from_sql_nullable(&self.ty, raw).unwrap())
            }
        }

        impl<'a, T: FromSql<'a>> FromSql<'a> for ArrayIterator<'a, T> {
            fn from_sql(
                ty: &Type,
                raw: &'a [u8],
            ) -> Result<ArrayIterator<'a, T>, Box<dyn std::error::Error + Sync + Send>>
            {
                // A member type mapped as its domain reads as the domain.
                let member_type = match *escape_domain(ty).kind() {
                    Kind::Array(ref member) if T::accepts(member) => member,
                    Kind::Array(ref member) => escape_domain(member),
                    _ => panic!("expected array type got {ty}"),
                };

                let array = array_from_sql(raw)?;
                if array.dimensions().count()? > 1 {
                    return Err("array contains too many dimensions".into());
                }

                Ok(ArrayIterator {
                    ty: member_type.clone(),
                    values: array.values(),
                    _type: PhantomData,
                })
            }

            fn accepts(ty: &Type) -> bool {
                match *ty.kind() {
                    Kind::Array(ref inner) => {
                        T::accepts(inner) || T::accepts(escape_domain(inner))
                    }
                    _ => false,
                }
            }
        }
    }
}

pub fn core_type_traits(dependency_analysis: &DependencyAnalysis) -> proc_macro2::TokenStream {
    let base_traits = quote! {
        use std::borrow::Cow;

        use super::domain::escape_domain_to_sql;
        use postgres_protocol::types::{self, ArrayDimension};
        use postgres_types::{private::BytesMut, to_sql_checked, IsNull, Kind, ToSql, Type};

        pub trait StringSql: std::fmt::Debug + ToSql + Sync {}
        impl<T: StringSql> StringSql for &T {}
        impl StringSql for String {}
        impl StringSql for &str {}
        impl StringSql for Cow<'_, str> {}
        impl StringSql for Box<str> {}

        pub trait BytesSql: std::fmt::Debug + ToSql + Send + Sync {}
        impl<T: BytesSql> BytesSql for &T {}
        impl BytesSql for Vec<u8> {}
        impl BytesSql for &[u8] {}
    };

    let json_traits = if dependency_analysis.json {
        quote! {
            pub trait JsonSql: std::fmt::Debug + ToSql + Sync + Send {}
            impl<T: JsonSql> JsonSql for &T {}
            impl JsonSql for serde_json::value::Value {}
            impl<T: serde::ser::Serialize + std::fmt::Debug + Sync + Send> JsonSql for postgres_types::Json<T> {}
        }
    } else {
        quote!()
    };

    let array_traits = quote! {
        pub trait ArraySql: std::fmt::Debug + ToSql + Send + Sync {
            type Item;
            fn escape_domain_to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>>;
        }

        impl<T: std::fmt::Debug + ToSql + Sync, A: ArraySql<Item = T>> ArraySql for &A {
            type Item = T;

            fn escape_domain_to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
                A::escape_domain_to_sql(self, ty, w)
            }
        }

        impl<T: std::fmt::Debug + ToSql + Send + Sync> ArraySql for Vec<T> {
            type Item = T;

            fn escape_domain_to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
                escape_domain_to_sql(ty, w, self.iter())
            }
        }

        impl<T: std::fmt::Debug + ToSql + Sync> ArraySql for &[T] {
            type Item = T;

            fn escape_domain_to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
                escape_domain_to_sql(ty, w, self.iter())
            }
        }

        impl<
            T: std::fmt::Debug + ToSql + Send + Sync,
            I: Iterator<Item = T> + ExactSizeIterator,
            F: Fn() -> I + Send + Sync,
        > ArraySql for IterSql<T, I, F> {
            type Item = T;

            fn escape_domain_to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
                escape_domain_to_sql(ty, w, (self.0)())
            }
        }

        /// A collection a `via-base` mapped array parameter is bound from.
        pub trait BaseValues<T>: Sync {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a;
        }

        impl<T, A: BaseValues<T> + ?Sized> BaseValues<T> for &A {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                A::base_values(self)
            }
        }

        impl<T: Sync> BaseValues<T> for [T] {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                self.iter()
            }
        }

        impl<T: Sync, const N: usize> BaseValues<T> for [T; N] {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                self.iter()
            }
        }

        impl<T: Sync> BaseValues<T> for Vec<T> {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                self.iter()
            }
        }

        impl<T: Sync> BaseValues<T> for Box<[T]> {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                self.iter()
            }
        }

        impl<T: Sync> BaseValues<T> for std::collections::BTreeSet<T> {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                self.iter()
            }
        }

        impl<T: Sync, S: Sync> BaseValues<T> for std::collections::HashSet<T, S> {
            fn base_values<'a>(&'a self) -> impl ExactSizeIterator<Item = &'a T>
            where
                T: 'a,
            {
                self.iter()
            }
        }

        pub struct IterSql<T: ToSql, I: Iterator<Item = T> + ExactSizeIterator, F: Fn() -> I + Sync>(pub F);

        impl<T: ToSql, I: Iterator<Item = T> + ExactSizeIterator, F: Fn() -> I + Sync> std::fmt::Debug
            for IterSql<T, I, F>
        {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple("ArrayFn").finish()
            }
        }

        // Taken from `postgres`
        impl<T: ToSql, I: Iterator<Item = T> + ExactSizeIterator, F: Fn() -> I + Sync> ToSql
            for IterSql<T, I, F>
        {
            fn to_sql(
                &self,
                ty: &Type,
                w: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
                let member_type = match *ty.kind() {
                    Kind::Array(ref member) => member,
                    _ => panic!("expected array type"),
                };

                let iter = (self.0)();

                let dimension = ArrayDimension {
                    len: downcast(iter.len())?,
                    lower_bound: 1,
                };

                types::array_to_sql(
                    Some(dimension),
                    member_type.oid(),
                    iter,
                    |e, w| match e.to_sql(member_type, w)? {
                        IsNull::No => Ok(postgres_protocol::IsNull::No),
                        IsNull::Yes => Ok(postgres_protocol::IsNull::Yes),
                    },
                    w,
                )?;
                Ok(IsNull::No)
            }

            fn accepts(ty: &Type) -> bool {
                match *ty.kind() {
                    Kind::Array(ref member) => T::accepts(member),
                    _ => false,
                }
            }

            to_sql_checked!();
        }

        // https://github.com/sfackler/rust-postgres/blob/765395f288861209a644c621bf72172acd482515/postgres-types/src/lib.rs
        fn downcast(len: usize) -> Result<i32, Box<dyn std::error::Error + Sync + Send>> {
            if len > i32::MAX as usize {
                Err("value too large to transmit".into())
            } else {
                Ok(len as i32)
            }
        }
    };

    quote! {
        #base_traits
        #json_traits
        #array_traits
    }
}

pub fn sync() -> proc_macro2::TokenStream {
    quote! {
        pub use generic_client::GenericClient;
        mod generic_client;

        use postgres::{
            types::{ToSql, Type},
            Error, Row, RowIter, Statement,
        };

        /// This trait allows you to bind parameters to a query using a single
        /// struct, rather than passing each bind parameter as a function parameter.
        pub trait Params<'c, 'a, 's, P, O, C> {
            fn params(&'s self, client: &'c mut C, params: &'a P) -> O;
        }

        pub fn one<C: GenericClient>(
            client: &mut C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<Row, Error> {
            if let Some(cached) = cached {
                client.query_one(cached, params)
            } else if C::stmt_cache() {
                let cached = client.prepare(query)?;
                client.query_one(&cached, params)
            } else if let Some(typed_params) = typed_params {
                client.query_typed_one(query, typed_params)
            } else {
                client.query_one(query, params)
            }
        }

        pub fn opt<C: GenericClient>(
            client: &mut C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<Option<Row>, Error> {
            if let Some(cached) = cached {
                client.query_opt(cached, params)
            } else if C::stmt_cache() {
                let cached = client.prepare(query)?;
                client.query_opt(&cached, params)
            } else if let Some(typed_params) = typed_params {
                client.query_typed_opt(query, typed_params)
            } else {
                client.query_opt(query, params)
            }
        }

        pub fn raw<'a, C: GenericClient>(
            client: &'a mut C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<RowIter<'a>, Error> {
            if let Some(cached) = cached {
                client.query_raw(cached, params)
            } else if C::stmt_cache() {
                let cached = client.prepare(query)?;
                client.query_raw(&cached, params)
            } else if let Some(typed_params) = typed_params {
                client.query_typed_raw(query, typed_params)
            } else {
                client.query_raw(query, params)
            }
        }

        pub fn execute<C: GenericClient>(
            client: &mut C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<u64, Error> {
            if let Some(cached) = cached {
                client.execute(cached, params)
            } else if C::stmt_cache() {
                let cached = client.prepare(query)?;
                client.execute(&cached, params)
            } else if let Some(typed_params) = typed_params {
                client.execute_typed(query, typed_params)
            } else {
                client.execute(query, params)
            }
        }
    }
}

pub fn async_() -> proc_macro2::TokenStream {
    quote! {
        pub use generic_client::GenericClient;
        mod generic_client;

        #[cfg(feature = "deadpool")]
        mod deadpool;

        use tokio_postgres::{
            types::{ToSql, Type},
            Error, Row, RowStream, Statement,
        };

        /// This trait allows you to bind parameters to a query using a single
        /// struct, rather than passing each bind parameter as a function parameter.
        pub trait Params<'c, 'a, 's, P, O, C> {
            fn params(&'s self, client: &'c C, params: &'a P) -> O;
        }

        pub async fn one<C: GenericClient>(
            client: &C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<Row, Error> {
            if let Some(cached) = cached {
                client.query_one(cached, params).await
            } else if C::stmt_cache() {
                let cached = client.prepare(query).await?;
                client.query_one(&cached, params).await
            } else if let Some(typed_params) = typed_params {
                client.query_typed_one(query, typed_params).await
            } else {
                client.query_one(query, params).await
            }
        }

        pub async fn opt<C: GenericClient>(
            client: &C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<Option<Row>, Error> {
            if let Some(cached) = cached {
                client.query_opt(cached, params).await
            } else if C::stmt_cache() {
                let cached = client.prepare(query).await?;
                client.query_opt(&cached, params).await
            } else if let Some(typed_params) = typed_params {
                client.query_typed_opt(query, typed_params).await
            } else {
                client.query_opt(query, params).await
            }
        }

        pub async fn raw<C: GenericClient>(
            client: &C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<RowStream, Error> {
            if let Some(cached) = cached {
                client.query_raw(cached, params).await
            } else if C::stmt_cache() {
                let cached = client.prepare(query).await?;
                client.query_raw(&cached, params).await
            } else if let Some(typed_params) = typed_params {
                client.query_typed_raw(query, typed_params).await
            } else {
                client.query_raw(query, params).await
            }
        }

        pub async fn execute<C: GenericClient>(
            client: &C,
            query: &str,
            params: &[&(dyn ToSql + Sync)],
            typed_params: Option<&[(&(dyn ToSql + Sync), Type)]>,
            cached: Option<&Statement>,
        ) -> Result<u64, Error> {
            if let Some(cached) = cached {
                client.execute(cached, params).await
            } else if C::stmt_cache() {
                let cached = client.prepare(query).await?;
                client.execute(&cached, params).await
            } else if let Some(typed_params) = typed_params {
                client.execute_typed(query, typed_params).await
            } else {
                client.execute(query, params).await
            }
        }
    }
}

/// Emits one shared set of method signatures as trait declarations or as
/// forwarding methods for a concrete client type.
fn backend_methods(
    is_async: bool,
    target: Option<TokenStream>,
    prepare: TokenStream,
) -> TokenStream {
    let (receiver, extra_query_bounds, raw_type) = if is_async {
        (quote!(&self), quote!(+ Sync + Send), quote!(RowStream))
    } else {
        (quote!(&mut self), quote!(), quote!(RowIter<'_>))
    };

    let async_impl = is_async && target.is_some();
    let asyncness = if async_impl { quote!(async) } else { quote!() };

    let ret = |ty: TokenStream| {
        if is_async && target.is_none() {
            quote!(impl Future<Output = Result<#ty, Error>> + Send)
        } else {
            quote!(Result<#ty, Error>)
        }
    };
    let body = |call: TokenStream| match target.as_ref() {
        None => quote!(;),
        Some(_) if is_async => quote!({ #call.await }),
        Some(_) => quote!({ #call }),
    };
    let forward = |method: TokenStream, args: TokenStream| match target.as_ref() {
        Some(target) => quote!(#target::#method(self, #args)),
        None => quote!(),
    };

    let prepare_body = body(prepare);
    let execute_body = body(forward(quote!(execute), quote!(query, params)));
    let execute_typed_body = body(forward(
        quote!(execute_typed),
        quote!(statement, typed_params),
    ));
    let query_one_body = body(forward(quote!(query_one), quote!(statement, params)));
    let query_typed_one_body = body(forward(
        quote!(query_typed_one),
        quote!(statement, typed_params),
    ));
    let query_opt_body = body(forward(quote!(query_opt), quote!(statement, params)));
    let query_typed_opt_body = body(forward(
        quote!(query_typed_opt),
        quote!(statement, typed_params),
    ));
    let query_body = body(forward(quote!(query), quote!(query, params)));
    let query_raw_body = body(forward(
        quote!(query_raw),
        quote!(statement, params.iter().copied()),
    ));
    let query_typed_raw_body = body(forward(
        quote!(query_typed_raw),
        quote!(statement, typed_params.iter().cloned()),
    ));

    let ret_statement = ret(quote!(Statement));
    let ret_u64 = ret(quote!(u64));
    let ret_row = ret(quote!(Row));
    let ret_opt_row = ret(quote!(Option<Row>));
    let ret_rows = ret(quote!(Vec<Row>));
    let ret_raw = ret(raw_type.clone());

    quote! {
        #asyncness fn prepare(#receiver, query: &str) -> #ret_statement #prepare_body

        #asyncness fn execute<T>(
            #receiver,
            query: &T,
            params: &[&(dyn ToSql + Sync)],
        ) -> #ret_u64
        where
            T: ?Sized + ToStatement #extra_query_bounds
        #execute_body

        #asyncness fn execute_typed(
            #receiver,
            statement: &str,
            typed_params: &[(&(dyn ToSql + Sync), Type)],
        ) -> #ret_u64
        #execute_typed_body

        #asyncness fn query_one<T>(
            #receiver,
            statement: &T,
            params: &[&(dyn ToSql + Sync)],
        ) -> #ret_row
        where
            T: ?Sized + ToStatement #extra_query_bounds
        #query_one_body

        #asyncness fn query_typed_one(
            #receiver,
            statement: &str,
            typed_params: &[(&(dyn ToSql + Sync), Type)],
        ) -> #ret_row
        #query_typed_one_body

        #asyncness fn query_opt<T>(
            #receiver,
            statement: &T,
            params: &[&(dyn ToSql + Sync)],
        ) -> #ret_opt_row
        where
            T: ?Sized + ToStatement #extra_query_bounds
        #query_opt_body

        #asyncness fn query_typed_opt(
            #receiver,
            statement: &str,
            typed_params: &[(&(dyn ToSql + Sync), Type)],
        ) -> #ret_opt_row
        #query_typed_opt_body

        #asyncness fn query<T>(
            #receiver,
            query: &T,
            params: &[&(dyn ToSql + Sync)],
        ) -> #ret_rows
        where
            T: ?Sized + ToStatement #extra_query_bounds
        #query_body

        #asyncness fn query_raw<T>(
            #receiver,
            statement: &T,
            params: &[&(dyn ToSql + Sync)],
        ) -> #ret_raw
        where
            T: ?Sized + ToStatement #extra_query_bounds
        #query_raw_body

        #asyncness fn query_typed_raw(
            #receiver,
            statement: &str,
            typed_params: &[(&(dyn ToSql + Sync), Type)],
        ) -> #ret_raw
        #query_typed_raw_body
    }
}

pub fn sync_generic_client() -> proc_macro2::TokenStream {
    let trait_methods = backend_methods(false, None, quote!());
    let transaction_methods = backend_methods(
        false,
        Some(quote!(Transaction)),
        quote!(Transaction::prepare(self, query)),
    );
    let client_methods = backend_methods(
        false,
        Some(quote!(Client)),
        quote!(Client::prepare(self, query)),
    );

    quote! {
        use postgres::{
            types::{ToSql, Type},
            Client, Error, Row, RowIter, Statement, ToStatement, Transaction,
        };

        /// Abstraction over multiple types of synchronous clients.
        /// This allows you to use postgres clients and transactions interchangeably.
        pub trait GenericClient {
            fn stmt_cache() -> bool {
                false
            }

            #trait_methods
        }

        impl GenericClient for Transaction<'_> {
            #transaction_methods
        }

        impl GenericClient for Client {
            #client_methods
        }
    }
}

pub fn async_generic_client() -> proc_macro2::TokenStream {
    let trait_methods = backend_methods(true, None, quote!());
    let transaction_methods = backend_methods(
        true,
        Some(quote!(Transaction)),
        quote!(Transaction::prepare(self, query)),
    );
    let client_methods = backend_methods(
        true,
        Some(quote!(Client)),
        quote!(Client::prepare(self, query)),
    );

    quote! {
        use std::future::Future;
        use tokio_postgres::{
            types::{ToSql, Type},
            Client, Error, Row, RowStream, Statement, ToStatement, Transaction,
        };

        /// Abstraction over multiple types of asynchronous clients.
        /// This allows you to use tokio_postgres clients and transactions interchangeably.
        ///
        /// In addition, when the `deadpool` feature is enabled (default), this trait also
        /// abstracts over deadpool clients and transactions
        pub trait GenericClient: Send + Sync {
            fn stmt_cache() -> bool {
                false
            }

            #trait_methods
        }

        impl GenericClient for Transaction<'_> {
            #transaction_methods
        }

        impl GenericClient for Client {
            #client_methods
        }
    }
}

pub fn async_deadpool() -> proc_macro2::TokenStream {
    let client_methods = backend_methods(
        true,
        Some(quote!(PgClient)),
        quote!(ClientWrapper::prepare_cached(self, query)),
    );
    let transaction_methods = backend_methods(
        true,
        Some(quote!(PgTransaction)),
        quote!(DeadpoolTransaction::prepare_cached(self, query)),
    );

    quote! {
        use deadpool_postgres::{
            Client as DeadpoolClient, ClientWrapper, Transaction as DeadpoolTransaction,
        };
        use tokio_postgres::{
            types::{ToSql, Type},
            Client as PgClient, Error, Row, RowStream, Statement, ToStatement,
            Transaction as PgTransaction,
        };

        use super::generic_client::GenericClient;

        impl GenericClient for DeadpoolClient {
            fn stmt_cache() -> bool {
                true
            }

            #client_methods
        }

        impl GenericClient for DeadpoolTransaction<'_> {
            fn stmt_cache() -> bool {
                false
            }

            #transaction_methods
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// Render a token stream the way `Vfs` does, so assertions read like the
    /// file that ends up on disk.
    fn render(tokens: proc_macro2::TokenStream) -> String {
        prettyplease::unparse(&syn::parse2(tokens).unwrap())
    }

    fn shared_config() -> Config {
        Config::builder()
            .r#async(true)
            .sync(true)
            .shared_runtime("db-runtime")
            .build()
    }

    #[test]
    fn inline_scaffold_is_the_default() {
        let config = Config::builder().r#async(true).sync(true).build();
        let mut vfs = Vfs::empty();
        gen_clients(&mut vfs, &DependencyAnalysis::default(), &config);

        assert_eq!(
            vfs.paths(),
            [
                Path::new("src/array_iterator.rs"),
                Path::new("src/client/async_/deadpool.rs"),
                Path::new("src/client/async_/generic_client.rs"),
                Path::new("src/client/async_.rs"),
                Path::new("src/client/sync/generic_client.rs"),
                Path::new("src/client/sync.rs"),
                Path::new("src/client.rs"),
                Path::new("src/domain.rs"),
                Path::new("src/type_traits.rs"),
                Path::new("src/utils.rs"),
            ]
        );

        let lib = render(gen_lib(&DependencyAnalysis::default(), &config));
        assert!(lib.contains("mod type_traits;"));
        assert!(lib.contains(
            "pub use type_traits::{ArraySql, BaseValues, BytesSql, IterSql, StringSql};"
        ));
    }

    #[test]
    fn shared_runtime_emits_no_scaffold() {
        let mut vfs = Vfs::empty();
        gen_clients(&mut vfs, &DependencyAnalysis::default(), &shared_config());

        assert!(
            vfs.paths().is_empty(),
            "the shared runtime crate provides the scaffold"
        );
    }

    #[test]
    fn shared_runtime_is_re_exported_under_the_same_paths() {
        let lib = render(gen_lib(&DependencyAnalysis::default(), &shared_config()));

        // The crate name is hyphenated, the Rust path is not
        assert!(lib.contains("pub use db_runtime::client;"));
        assert!(lib.contains("pub use db_runtime::ArrayIterator;"));
        assert!(lib.contains("pub use db_runtime::{Domain, DomainArray};"));
        assert!(lib.contains(
            "AsBase, BaseArray, FromBase, FromBaseArray, IntoBase, NullableAsBase,\n    NullableBaseArray, NullableFromBaseArray, NullableIntoBase,"
        ));
        assert!(
            lib.contains(
                "pub use db_runtime::{ArraySql, BaseValues, BytesSql, IterSql, StringSql};"
            )
        );

        assert!(!lib.contains("mod type_traits;"));
        assert!(!lib.contains("mod domain;"));
        assert!(!lib.contains("mod array_iterator;"));
        assert!(!lib.contains("mod utils;"));
    }

    #[test]
    fn json_trait_stays_narrowed_per_crate() {
        let json = DependencyAnalysis {
            json: true,
            ..DependencyAnalysis::default()
        };

        let without = render(gen_lib(&DependencyAnalysis::default(), &shared_config()));
        assert!(!without.contains("JsonSql"));

        let with = render(gen_lib(&json, &shared_config()));
        assert!(with.contains("pub use db_runtime::JsonSql;"));
    }

    #[test]
    fn runtime_crate_holds_the_scaffold_and_the_superset_of_traits() {
        let config = Config::builder().r#async(true).sync(true).build();
        let mut vfs = Vfs::empty();
        gen_runtime_clients(&mut vfs, &config);

        assert_eq!(
            vfs.paths(),
            [
                Path::new("src/array_iterator.rs"),
                Path::new("src/client/async_/deadpool.rs"),
                Path::new("src/client/async_/generic_client.rs"),
                Path::new("src/client/async_.rs"),
                Path::new("src/client/sync/generic_client.rs"),
                Path::new("src/client/sync.rs"),
                Path::new("src/client.rs"),
                Path::new("src/domain.rs"),
                Path::new("src/type_traits.rs"),
                Path::new("src/utils.rs"),
            ]
        );

        // `JsonSql` is unconditional here, the runtime is generated without
        // knowing which queries will use it
        let type_traits = render(core_type_traits(&DependencyAnalysis::runtime()));
        assert!(type_traits.contains("pub trait JsonSql"));

        let lib = render(gen_runtime_lib(&config));
        assert!(lib.contains(
            "pub use type_traits::{ArraySql, BaseValues, BytesSql, IterSql, JsonSql, StringSql};"
        ));
        assert!(!lib.contains("pub mod queries;"));
        assert!(!lib.contains("pub mod types;"));
    }

    #[test]
    fn async_only_runtime_never_names_postgres() {
        let config = Config::builder().r#async(true).sync(false).build();
        let lib = render(gen_runtime_lib(&config));

        assert!(lib.contains("pub use tokio_postgres;"));
        assert!(lib.contains("pub use tokio_postgres::fallible_iterator;"));
        assert!(!lib.contains("pub use postgres"));
    }

    #[test]
    fn runtime_with_sync_re_exports_postgres() {
        let both = render(gen_runtime_lib(
            &Config::builder().r#async(true).sync(true).build(),
        ));
        assert!(both.contains("pub use postgres;"));

        let sync_only = render(gen_runtime_lib(
            &Config::builder().r#async(false).sync(true).build(),
        ));
        assert!(sync_only.contains("pub use postgres;"));
    }

    #[test]
    fn runtime_crate_exposes_both_client_modules() {
        // A generated crate keeps the single flavour module private, but query
        // code in another crate has to be able to name it
        let async_only = render(runtime_client(&Config::builder().r#async(true).build()));
        assert!(async_only.contains("pub mod async_;"));

        let sync_only = render(runtime_client(
            &Config::builder().r#async(false).sync(true).build(),
        ));
        assert!(sync_only.contains("pub mod sync;"));
    }

    #[test]
    fn wasm_feature_selects_the_async_client_by_default() {
        let config = Config::builder().r#async(true).sync(true).build();
        let lib = render(gen_lib(&DependencyAnalysis::default(), &config));

        assert!(lib.contains(r#"#[cfg(any(feature = "deadpool", feature = "wasm-async"))]"#));
        assert!(lib.contains(r#"#[cfg(not(any(feature = "deadpool", feature = "wasm-async")))]"#));
    }

    #[test]
    fn suppressed_wasm_feature_leaves_deadpool_alone() {
        let config = Config::builder()
            .r#async(true)
            .sync(true)
            .wasm_features(false)
            .build();
        let lib = render(gen_lib(&DependencyAnalysis::default(), &config));

        assert!(!lib.contains("wasm-async"));
        assert!(lib.contains(r#"#[cfg(feature = "deadpool")]"#));
        assert!(lib.contains(r#"#[cfg(not(feature = "deadpool"))]"#));
        assert!(lib.contains("pub use tokio_postgres;"));
        assert!(lib.contains("pub use postgres;"));
    }

    fn lib(sync: bool, asynchronous: bool) -> String {
        let config = Config {
            sync,
            r#async: asynchronous,
            ..Config::default()
        };
        gen_lib(&DependencyAnalysis::default(), &config).to_string()
    }

    fn reexports(lib: &str, krate: &str) -> bool {
        lib.contains(&format!("pub use {krate} ;"))
    }

    #[test]
    fn async_only_lib_does_not_reexport_postgres() {
        let lib = lib(false, true);

        assert!(reexports(&lib, "tokio_postgres"));
        assert!(!reexports(&lib, "postgres"));
    }

    #[test]
    fn sync_lib_reexports_postgres() {
        for (sync, asynchronous) in [(true, false), (true, true)] {
            assert!(
                reexports(&lib(sync, asynchronous), "postgres"),
                "missing postgres re-export for sync={sync}, async={asynchronous}"
            );
        }
    }
}
