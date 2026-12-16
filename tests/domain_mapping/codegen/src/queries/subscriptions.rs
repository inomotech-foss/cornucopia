// This file was generated with `cornucopia`. Do not modify.

#[derive(Debug)]
pub struct InsertSubscriptionParams {
    pub imsi: plain_types::Imsi,
    pub spare: Option<plain_types::Imsi>,
    pub priority: plain_types::Priority,
    pub info: crate::types::SubscriptionInfoBorrowed,
}
#[derive(Debug)]
pub struct SelectPriorityByImsiParams {
    pub imsi: plain_types::Imsi,
    pub spare: Option<plain_types::Imsi>,
    pub priority: plain_types::Priority,
}
#[derive(Debug)]
pub struct CountSubscriptionsByImsiParams<
    T1: crate::BaseValues<Option<plain_types::Imsi>>,
    T2: crate::BaseValues<plain_types::Priority>,
> {
    pub imsis: Option<T1>,
    pub priorities: T2,
}
#[derive(Debug)]
pub struct InsertSubscriptionGroupParams<
    T1: crate::BaseValues<plain_types::Imsi>,
    T2: crate::BaseValues<Option<plain_types::Imsi>>,
> {
    pub imsis: T1,
    pub spares: Option<T2>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SelectSubscriptions {
    pub imsi: plain_types::Imsi,
    pub spare: Option<plain_types::Imsi>,
    pub priority: plain_types::Priority,
    pub info: crate::types::SubscriptionInfo,
}
pub struct SelectSubscriptionsBorrowed {
    pub imsi: plain_types::Imsi,
    pub spare: Option<plain_types::Imsi>,
    pub priority: plain_types::Priority,
    pub info: crate::types::SubscriptionInfoBorrowed,
}
impl From<SelectSubscriptionsBorrowed> for SelectSubscriptions {
    fn from(
        SelectSubscriptionsBorrowed {
            imsi,
            spare,
            priority,
            info,
        }: SelectSubscriptionsBorrowed,
    ) -> Self {
        Self {
            imsi: imsi.into(),
            spare: spare.map(|v| v.into()),
            priority: priority.into(),
            info: info.into(),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct SelectSubscriptionGroups {
    pub imsis: Vec<plain_types::Imsi>,
    pub spares: Option<Vec<Option<plain_types::Imsi>>>,
}
pub struct SelectSubscriptionGroupsBorrowed {
    pub imsis: Vec<plain_types::Imsi>,
    pub spares: Option<Vec<Option<plain_types::Imsi>>>,
}
impl From<SelectSubscriptionGroupsBorrowed> for SelectSubscriptionGroups {
    fn from(
        SelectSubscriptionGroupsBorrowed { imsis, spares }: SelectSubscriptionGroupsBorrowed,
    ) -> Self {
        Self { imsis, spares }
    }
}
use crate::client::sync::GenericClient;
use postgres::fallible_iterator::FallibleIterator;
pub struct SelectSubscriptionsQuery<'c, 'a, 's, C: GenericClient, T, const N: usize> {
    client: &'c mut C,
    params: [&'a (dyn postgres_types::ToSql + Sync); N],
    typed_params: Option<[(&'a (dyn postgres_types::ToSql + Sync), postgres_types::Type); N]>,
    query: &'static str,
    cached: Option<&'s postgres::Statement>,
    extractor: fn(&postgres::Row) -> Result<SelectSubscriptionsBorrowed, postgres::Error>,
    mapper: fn(SelectSubscriptionsBorrowed) -> T,
}
impl<'c, 'a, 's, C, T: 'c, const N: usize> SelectSubscriptionsQuery<'c, 'a, 's, C, T, N>
where
    C: GenericClient,
{
    pub fn map<R>(
        self,
        mapper: fn(SelectSubscriptionsBorrowed) -> R,
    ) -> SelectSubscriptionsQuery<'c, 'a, 's, C, R, N> {
        SelectSubscriptionsQuery {
            client: self.client,
            params: self.params,
            typed_params: self.typed_params,
            query: self.query,
            cached: self.cached,
            extractor: self.extractor,
            mapper,
        }
    }
    pub fn one(self) -> Result<T, postgres::Error> {
        let row = crate::client::sync::one(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok((self.mapper)((self.extractor)(&row)?))
    }
    pub fn all(self) -> Result<Vec<T>, postgres::Error> {
        self.iter()?.collect()
    }
    pub fn opt(self) -> Result<Option<T>, postgres::Error> {
        let opt_row = crate::client::sync::opt(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok(opt_row
            .map(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
            .transpose()?)
    }
    pub fn iter(
        self,
    ) -> Result<impl Iterator<Item = Result<T, postgres::Error>> + 'c, postgres::Error> {
        let stream = crate::client::sync::raw(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        let mapped = stream.iterator().map(move |res| {
            res.and_then(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
        });
        Ok(mapped)
    }
}
pub struct PlaintypesPriorityQuery<'c, 'a, 's, C: GenericClient, T, const N: usize> {
    client: &'c mut C,
    params: [&'a (dyn postgres_types::ToSql + Sync); N],
    typed_params: Option<[(&'a (dyn postgres_types::ToSql + Sync), postgres_types::Type); N]>,
    query: &'static str,
    cached: Option<&'s postgres::Statement>,
    extractor: fn(&postgres::Row) -> Result<plain_types::Priority, postgres::Error>,
    mapper: fn(plain_types::Priority) -> T,
}
impl<'c, 'a, 's, C, T: 'c, const N: usize> PlaintypesPriorityQuery<'c, 'a, 's, C, T, N>
where
    C: GenericClient,
{
    pub fn map<R>(
        self,
        mapper: fn(plain_types::Priority) -> R,
    ) -> PlaintypesPriorityQuery<'c, 'a, 's, C, R, N> {
        PlaintypesPriorityQuery {
            client: self.client,
            params: self.params,
            typed_params: self.typed_params,
            query: self.query,
            cached: self.cached,
            extractor: self.extractor,
            mapper,
        }
    }
    pub fn one(self) -> Result<T, postgres::Error> {
        let row = crate::client::sync::one(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok((self.mapper)((self.extractor)(&row)?))
    }
    pub fn all(self) -> Result<Vec<T>, postgres::Error> {
        self.iter()?.collect()
    }
    pub fn opt(self) -> Result<Option<T>, postgres::Error> {
        let opt_row = crate::client::sync::opt(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok(opt_row
            .map(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
            .transpose()?)
    }
    pub fn iter(
        self,
    ) -> Result<impl Iterator<Item = Result<T, postgres::Error>> + 'c, postgres::Error> {
        let stream = crate::client::sync::raw(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        let mapped = stream.iterator().map(move |res| {
            res.and_then(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
        });
        Ok(mapped)
    }
}
pub struct I64Query<'c, 'a, 's, C: GenericClient, T, const N: usize> {
    client: &'c mut C,
    params: [&'a (dyn postgres_types::ToSql + Sync); N],
    typed_params: Option<[(&'a (dyn postgres_types::ToSql + Sync), postgres_types::Type); N]>,
    query: &'static str,
    cached: Option<&'s postgres::Statement>,
    extractor: fn(&postgres::Row) -> Result<i64, postgres::Error>,
    mapper: fn(i64) -> T,
}
impl<'c, 'a, 's, C, T: 'c, const N: usize> I64Query<'c, 'a, 's, C, T, N>
where
    C: GenericClient,
{
    pub fn map<R>(self, mapper: fn(i64) -> R) -> I64Query<'c, 'a, 's, C, R, N> {
        I64Query {
            client: self.client,
            params: self.params,
            typed_params: self.typed_params,
            query: self.query,
            cached: self.cached,
            extractor: self.extractor,
            mapper,
        }
    }
    pub fn one(self) -> Result<T, postgres::Error> {
        let row = crate::client::sync::one(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok((self.mapper)((self.extractor)(&row)?))
    }
    pub fn all(self) -> Result<Vec<T>, postgres::Error> {
        self.iter()?.collect()
    }
    pub fn opt(self) -> Result<Option<T>, postgres::Error> {
        let opt_row = crate::client::sync::opt(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok(opt_row
            .map(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
            .transpose()?)
    }
    pub fn iter(
        self,
    ) -> Result<impl Iterator<Item = Result<T, postgres::Error>> + 'c, postgres::Error> {
        let stream = crate::client::sync::raw(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        let mapped = stream.iterator().map(move |res| {
            res.and_then(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
        });
        Ok(mapped)
    }
}
pub struct SelectSubscriptionGroupsQuery<'c, 'a, 's, C: GenericClient, T, const N: usize> {
    client: &'c mut C,
    params: [&'a (dyn postgres_types::ToSql + Sync); N],
    typed_params: Option<[(&'a (dyn postgres_types::ToSql + Sync), postgres_types::Type); N]>,
    query: &'static str,
    cached: Option<&'s postgres::Statement>,
    extractor: fn(&postgres::Row) -> Result<SelectSubscriptionGroupsBorrowed, postgres::Error>,
    mapper: fn(SelectSubscriptionGroupsBorrowed) -> T,
}
impl<'c, 'a, 's, C, T: 'c, const N: usize> SelectSubscriptionGroupsQuery<'c, 'a, 's, C, T, N>
where
    C: GenericClient,
{
    pub fn map<R>(
        self,
        mapper: fn(SelectSubscriptionGroupsBorrowed) -> R,
    ) -> SelectSubscriptionGroupsQuery<'c, 'a, 's, C, R, N> {
        SelectSubscriptionGroupsQuery {
            client: self.client,
            params: self.params,
            typed_params: self.typed_params,
            query: self.query,
            cached: self.cached,
            extractor: self.extractor,
            mapper,
        }
    }
    pub fn one(self) -> Result<T, postgres::Error> {
        let row = crate::client::sync::one(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok((self.mapper)((self.extractor)(&row)?))
    }
    pub fn all(self) -> Result<Vec<T>, postgres::Error> {
        self.iter()?.collect()
    }
    pub fn opt(self) -> Result<Option<T>, postgres::Error> {
        let opt_row = crate::client::sync::opt(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        Ok(opt_row
            .map(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
            .transpose()?)
    }
    pub fn iter(
        self,
    ) -> Result<impl Iterator<Item = Result<T, postgres::Error>> + 'c, postgres::Error> {
        let stream = crate::client::sync::raw(
            self.client,
            self.query,
            &self.params,
            self.typed_params.as_ref().map(|p| p.as_slice()),
            self.cached,
        )?;
        let mapped = stream.iterator().map(move |res| {
            res.and_then(|row| {
                let extracted = (self.extractor)(&row)?;
                Ok((self.mapper)(extracted))
            })
        });
        Ok(mapped)
    }
}
pub struct InsertSubscriptionStmt(&'static str, Option<postgres::Statement>);
pub fn insert_subscription() -> InsertSubscriptionStmt {
    InsertSubscriptionStmt(
        "INSERT INTO subscriptions (imsi, spare, priority, info) VALUES ($1, $2, $3, $4)",
        None,
    )
}
impl InsertSubscriptionStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient>(
        &'s self,
        client: &'c mut C,
        imsi: &'a plain_types::Imsi,
        spare: &'a Option<plain_types::Imsi>,
        priority: &'a plain_types::Priority,
        info: &'a crate::types::SubscriptionInfoBorrowed,
    ) -> Result<u64, postgres::Error> {
        let typed_params: Option<[(&(dyn postgres_types::ToSql + Sync), postgres_types::Type); 4]> =
            None;
        crate::client::sync::execute(
            client,
            self.0,
            &[
                crate::AsBase::<plain_types::Imsi, str>::from_ref(imsi),
                crate::NullableAsBase::<plain_types::Imsi, str>::from_ref(spare),
                crate::IntoBase::<plain_types::Priority, i16>::from_ref(priority),
                info,
            ],
            typed_params.as_ref().map(|params| params.as_slice()),
            self.1.as_ref(),
        )
    }
}
impl<'c, 'a, 's, C: GenericClient>
    crate::client::sync::Params<
        'c,
        'a,
        's,
        InsertSubscriptionParams,
        Result<u64, postgres::Error>,
        C,
    > for InsertSubscriptionStmt
{
    fn params(
        &'s self,
        client: &'c mut C,
        params: &'a InsertSubscriptionParams,
    ) -> Result<u64, postgres::Error> {
        self.bind(
            client,
            &params.imsi,
            &params.spare,
            &params.priority,
            &params.info,
        )
    }
}
pub struct SelectSubscriptionsStmt(&'static str, Option<postgres::Statement>);
pub fn select_subscriptions() -> SelectSubscriptionsStmt {
    SelectSubscriptionsStmt(
        "SELECT imsi, spare, priority, info FROM subscriptions ORDER BY id",
        None,
    )
}
impl SelectSubscriptionsStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient>(
        &'s self,
        client: &'c mut C,
    ) -> SelectSubscriptionsQuery<'c, 'a, 's, C, SelectSubscriptions, 0> {
        SelectSubscriptionsQuery {
            client,
            params: [],
            typed_params: Some([]),
            query: self.0,
            cached: self.1.as_ref(),
            extractor:
                |row: &postgres::Row| -> Result<SelectSubscriptionsBorrowed, postgres::Error> {
                    Ok(SelectSubscriptionsBorrowed {
                        imsi: row
                            .try_get::<_, crate::FromBase<plain_types::Imsi, String>>(0)?
                            .0,
                        spare: row
                            .try_get::<_, Option<crate::FromBase<plain_types::Imsi, String>>>(1)?
                            .map(|w| w.0),
                        priority: row
                            .try_get::<_, crate::FromBase<plain_types::Priority, i16>>(2)?
                            .0,
                        info: row.try_get(3)?,
                    })
                },
            mapper: |it| SelectSubscriptions::from(it),
        }
    }
}
pub struct SelectPriorityByImsiStmt(&'static str, Option<postgres::Statement>);
pub fn select_priority_by_imsi() -> SelectPriorityByImsiStmt {
    SelectPriorityByImsiStmt(
        "SELECT priority FROM subscriptions WHERE imsi = $1::imsi AND spare IS NOT DISTINCT FROM $2::imsi AND priority = $3::priority",
        None,
    )
}
impl SelectPriorityByImsiStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient>(
        &'s self,
        client: &'c mut C,
        imsi: &'a plain_types::Imsi,
        spare: &'a Option<plain_types::Imsi>,
        priority: &'a plain_types::Priority,
    ) -> PlaintypesPriorityQuery<'c, 'a, 's, C, plain_types::Priority, 3> {
        PlaintypesPriorityQuery {
            client,
            params: [
                crate::AsBase::<plain_types::Imsi, str>::from_ref(imsi),
                crate::NullableAsBase::<plain_types::Imsi, str>::from_ref(spare),
                crate::IntoBase::<plain_types::Priority, i16>::from_ref(priority),
            ],
            typed_params: None,
            query: self.0,
            cached: self.1.as_ref(),
            extractor: |row| {
                Ok(row
                    .try_get::<_, crate::FromBase<plain_types::Priority, i16>>(0)?
                    .0)
            },
            mapper: |it| it.into(),
        }
    }
}
impl<'c, 'a, 's, C: GenericClient>
    crate::client::sync::Params<
        'c,
        'a,
        's,
        SelectPriorityByImsiParams,
        PlaintypesPriorityQuery<'c, 'a, 's, C, plain_types::Priority, 3>,
        C,
    > for SelectPriorityByImsiStmt
{
    fn params(
        &'s self,
        client: &'c mut C,
        params: &'a SelectPriorityByImsiParams,
    ) -> PlaintypesPriorityQuery<'c, 'a, 's, C, plain_types::Priority, 3> {
        self.bind(client, &params.imsi, &params.spare, &params.priority)
    }
}
pub struct InsertUncheckedImsiStmt(&'static str, Option<postgres::Statement>);
pub fn insert_unchecked_imsi() -> InsertUncheckedImsiStmt {
    InsertUncheckedImsiStmt(
        "INSERT INTO subscriptions (imsi, priority) VALUES ($1::text, 1)",
        None,
    )
}
impl InsertUncheckedImsiStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient, T1: crate::StringSql>(
        &'s self,
        client: &'c mut C,
        imsi: &'a T1,
    ) -> Result<u64, postgres::Error> {
        let typed_params: Option<[(&(dyn postgres_types::ToSql + Sync), postgres_types::Type); 1]> =
            Some([(imsi, postgres_types::Type::TEXT)]);
        crate::client::sync::execute(
            client,
            self.0,
            &[imsi],
            typed_params.as_ref().map(|params| params.as_slice()),
            self.1.as_ref(),
        )
    }
}
pub struct DeleteSubscriptionsStmt(&'static str, Option<postgres::Statement>);
pub fn delete_subscriptions() -> DeleteSubscriptionsStmt {
    DeleteSubscriptionsStmt("DELETE FROM subscriptions", None)
}
impl DeleteSubscriptionsStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient>(
        &'s self,
        client: &'c mut C,
    ) -> Result<u64, postgres::Error> {
        let typed_params: Option<[(&(dyn postgres_types::ToSql + Sync), postgres_types::Type); 0]> =
            Some([]);
        crate::client::sync::execute(
            client,
            self.0,
            &[],
            typed_params.as_ref().map(|params| params.as_slice()),
            self.1.as_ref(),
        )
    }
}
pub struct CountSubscriptionsByImsiStmt(&'static str, Option<postgres::Statement>);
pub fn count_subscriptions_by_imsi() -> CountSubscriptionsByImsiStmt {
    CountSubscriptionsByImsiStmt(
        "SELECT count(*) FROM subscriptions WHERE imsi = ANY($1::imsi[]) OR priority = ANY($2::priority[])",
        None,
    )
}
impl CountSubscriptionsByImsiStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<
        'c,
        'a,
        's,
        C: GenericClient,
        T1: crate::BaseValues<Option<plain_types::Imsi>>,
        T2: crate::BaseValues<plain_types::Priority>,
    >(
        &'s self,
        client: &'c mut C,
        imsis: &'a Option<T1>,
        priorities: &'a T2,
    ) -> I64Query<'c, 'a, 's, C, i64, 2> {
        I64Query {
            client,
            params: [
                crate::NullableBaseArray::<
                    _,
                    crate::NullableAsBase<plain_types::Imsi, str>,
                >::from_ref(imsis),
                crate::BaseArray::<
                    _,
                    crate::IntoBase<plain_types::Priority, i16>,
                >::from_ref(priorities),
            ],
            typed_params: None,
            query: self.0,
            cached: self.1.as_ref(),
            extractor: |row| Ok(row.try_get(0)?),
            mapper: |it| it,
        }
    }
}
impl<
    'c,
    'a,
    's,
    C: GenericClient,
    T1: crate::BaseValues<Option<plain_types::Imsi>>,
    T2: crate::BaseValues<plain_types::Priority>,
>
    crate::client::sync::Params<
        'c,
        'a,
        's,
        CountSubscriptionsByImsiParams<T1, T2>,
        I64Query<'c, 'a, 's, C, i64, 2>,
        C,
    > for CountSubscriptionsByImsiStmt
{
    fn params(
        &'s self,
        client: &'c mut C,
        params: &'a CountSubscriptionsByImsiParams<T1, T2>,
    ) -> I64Query<'c, 'a, 's, C, i64, 2> {
        self.bind(client, &params.imsis, &params.priorities)
    }
}
pub struct InsertSubscriptionGroupStmt(&'static str, Option<postgres::Statement>);
pub fn insert_subscription_group() -> InsertSubscriptionGroupStmt {
    InsertSubscriptionGroupStmt(
        "INSERT INTO subscription_groups (imsis, spares) VALUES ($1, $2)",
        None,
    )
}
impl InsertSubscriptionGroupStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<
        'c,
        'a,
        's,
        C: GenericClient,
        T1: crate::BaseValues<plain_types::Imsi>,
        T2: crate::BaseValues<Option<plain_types::Imsi>>,
    >(
        &'s self,
        client: &'c mut C,
        imsis: &'a T1,
        spares: &'a Option<T2>,
    ) -> Result<u64, postgres::Error> {
        let typed_params: Option<[(&(dyn postgres_types::ToSql + Sync), postgres_types::Type); 2]> =
            None;
        crate::client::sync::execute(
            client,
            self.0,
            &[
                crate::BaseArray::<
                    _,
                    crate::AsBase<plain_types::Imsi, str>,
                >::from_ref(imsis),
                crate::NullableBaseArray::<
                    _,
                    crate::NullableAsBase<plain_types::Imsi, str>,
                >::from_ref(spares),
            ],
            typed_params.as_ref().map(|params| params.as_slice()),
            self.1.as_ref(),
        )
    }
}
impl<
    'c,
    'a,
    's,
    C: GenericClient,
    T1: crate::BaseValues<plain_types::Imsi>,
    T2: crate::BaseValues<Option<plain_types::Imsi>>,
>
    crate::client::sync::Params<
        'c,
        'a,
        's,
        InsertSubscriptionGroupParams<T1, T2>,
        Result<u64, postgres::Error>,
        C,
    > for InsertSubscriptionGroupStmt
{
    fn params(
        &'s self,
        client: &'c mut C,
        params: &'a InsertSubscriptionGroupParams<T1, T2>,
    ) -> Result<u64, postgres::Error> {
        self.bind(client, &params.imsis, &params.spares)
    }
}
pub struct SelectSubscriptionGroupsStmt(&'static str, Option<postgres::Statement>);
pub fn select_subscription_groups() -> SelectSubscriptionGroupsStmt {
    SelectSubscriptionGroupsStmt(
        "SELECT imsis, spares FROM subscription_groups ORDER BY id",
        None,
    )
}
impl SelectSubscriptionGroupsStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient>(
        &'s self,
        client: &'c mut C,
    ) -> SelectSubscriptionGroupsQuery<'c, 'a, 's, C, SelectSubscriptionGroups, 0> {
        SelectSubscriptionGroupsQuery {
            client,
            params: [],
            typed_params: Some([]),
            query: self.0,
            cached: self.1.as_ref(),
            extractor:
                |row: &postgres::Row| -> Result<SelectSubscriptionGroupsBorrowed, postgres::Error> {
                    Ok(SelectSubscriptionGroupsBorrowed {
                    imsis: row
                        .try_get::<
                            _,
                            crate::FromBaseArray<plain_types::Imsi, String>,
                        >(0)?
                        .0,
                    spares: row
                        .try_get::<
                            _,
                            Option<
                                crate::NullableFromBaseArray<plain_types::Imsi, String>,
                            >,
                        >(1)?
                        .map(|w| w.0),
                })
                },
            mapper: |it| SelectSubscriptionGroups::from(it),
        }
    }
}
pub struct InsertUncheckedSubscriptionGroupStmt(&'static str, Option<postgres::Statement>);
pub fn insert_unchecked_subscription_group() -> InsertUncheckedSubscriptionGroupStmt {
    InsertUncheckedSubscriptionGroupStmt(
        "INSERT INTO subscription_groups (imsis) VALUES (ARRAY[$1::text]::imsi[])",
        None,
    )
}
impl InsertUncheckedSubscriptionGroupStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient, T1: crate::StringSql>(
        &'s self,
        client: &'c mut C,
        imsi: &'a T1,
    ) -> Result<u64, postgres::Error> {
        let typed_params: Option<[(&(dyn postgres_types::ToSql + Sync), postgres_types::Type); 1]> =
            Some([(imsi, postgres_types::Type::TEXT)]);
        crate::client::sync::execute(
            client,
            self.0,
            &[imsi],
            typed_params.as_ref().map(|params| params.as_slice()),
            self.1.as_ref(),
        )
    }
}
pub struct DeleteSubscriptionGroupsStmt(&'static str, Option<postgres::Statement>);
pub fn delete_subscription_groups() -> DeleteSubscriptionGroupsStmt {
    DeleteSubscriptionGroupsStmt("DELETE FROM subscription_groups", None)
}
impl DeleteSubscriptionGroupsStmt {
    pub fn prepare<'a, C: GenericClient>(
        mut self,
        client: &'a mut C,
    ) -> Result<Self, postgres::Error> {
        self.1 = Some(client.prepare(self.0)?);
        Ok(self)
    }
    pub fn bind<'c, 'a, 's, C: GenericClient>(
        &'s self,
        client: &'c mut C,
    ) -> Result<u64, postgres::Error> {
        let typed_params: Option<[(&(dyn postgres_types::ToSql + Sync), postgres_types::Type); 0]> =
            Some([]);
        crate::client::sync::execute(
            client,
            self.0,
            &[],
            typed_params.as_ref().map(|params| params.as_slice()),
            self.1.as_ref(),
        )
    }
}
