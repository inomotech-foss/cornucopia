// This file was generated with `cornucopia`. Do not modify.

#[doc(hidden)]
pub struct IccidRowValue(pub iccid_type::Iccid);
impl<'a> postgres_types::FromSql<'a> for IccidRowValue {
    fn from_sql(
        ty: &postgres_types::Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let domain_ty = postgres_types::Type::new(
            "iccid".to_string(),
            0,
            postgres_types::Kind::Domain(ty.clone()),
            ty.schema().to_string(),
        );
        Ok(IccidRowValue(
            <iccid_type::Iccid as postgres_types::FromSql>::from_sql(&domain_ty, raw)?,
        ))
    }
    fn accepts(_ty: &postgres_types::Type) -> bool {
        true
    }
}
#[derive(Debug, postgres_types::FromSql, Clone, PartialEq)]
#[postgres(name = "sim_info")]
pub struct SimInfo {
    #[postgres(name = "iccid")]
    pub iccid: iccid_type::Iccid,
    #[postgres(name = "note")]
    pub note: String,
}
#[derive(Debug)]
pub struct SimInfoBorrowed<'a> {
    pub iccid: iccid_type::Iccid,
    pub note: &'a str,
}
impl<'a> From<SimInfoBorrowed<'a>> for SimInfo {
    fn from(SimInfoBorrowed { iccid, note }: SimInfoBorrowed<'a>) -> Self {
        Self {
            iccid: iccid.into(),
            note: note.into(),
        }
    }
}
impl<'a> postgres_types::FromSql<'a> for SimInfoBorrowed<'a> {
    fn from_sql(
        ty: &postgres_types::Type,
        out: &'a [u8],
    ) -> Result<SimInfoBorrowed<'a>, Box<dyn std::error::Error + Sync + Send>> {
        let fields = match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => fields,
            _ => unreachable!(),
        };
        let mut out = out;
        let num_fields = postgres_types::private::read_be_i32(&mut out)?;
        if num_fields as usize != fields.len() {
            return std::result::Result::Err(std::convert::Into::into(format!(
                "invalid field count: {} vs {}",
                num_fields,
                fields.len()
            )));
        }
        let _oid = postgres_types::private::read_be_i32(&mut out)?;
        let iccid = postgres_types::private::read_value(fields[0].type_(), &mut out)?;
        let _oid = postgres_types::private::read_be_i32(&mut out)?;
        let note = postgres_types::private::read_value(fields[1].type_(), &mut out)?;
        Ok(SimInfoBorrowed { iccid, note })
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        ty.name() == "sim_info" && ty.schema() == "public"
    }
}
impl<'a> postgres_types::ToSql for SimInfoBorrowed<'a> {
    fn to_sql(
        &self,
        ty: &postgres_types::Type,
        out: &mut postgres_types::private::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        let SimInfoBorrowed { iccid, note } = self;
        let fields = match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => fields,
            _ => unreachable!(),
        };
        out.extend_from_slice(&(fields.len() as i32).to_be_bytes());
        for field in fields {
            out.extend_from_slice(&field.type_().oid().to_be_bytes());
            let base = out.len();
            out.extend_from_slice(&[0; 4]);
            let r = match field.name() {
                "iccid" => postgres_types::ToSql::to_sql(iccid, field.type_(), out),
                "note" => postgres_types::ToSql::to_sql(&crate::Domain(note), field.type_(), out),
                _ => unreachable!(),
            };
            let count = match r? {
                postgres_types::IsNull::Yes => -1,
                postgres_types::IsNull::No => {
                    let len = out.len() - base - 4;
                    if len > i32::MAX as usize {
                        return Err(Into::into("value too large to transmit"));
                    }
                    len as i32
                }
            };
            out[base..base + 4].copy_from_slice(&count.to_be_bytes());
        }
        Ok(postgres_types::IsNull::No)
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        if ty.name() != "sim_info" {
            return false;
        }
        match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => {
                if fields.len() != 2 {
                    return false;
                }
                fields.iter().all(|f| match f.name() {
                    "iccid" => <iccid_type::Iccid as postgres_types::ToSql>::accepts(f.type_()),
                    "note" => <crate::Domain<&'a str> as postgres_types::ToSql>::accepts(f.type_()),
                    _ => false,
                })
            }
            _ => false,
        }
    }
    fn to_sql_checked(
        &self,
        ty: &postgres_types::Type,
        out: &mut postgres_types::private::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        postgres_types::__to_sql_checked(self, ty, out)
    }
}
#[derive(Debug, postgres_types::FromSql, Clone, PartialEq)]
#[postgres(name = "sim_ref")]
pub struct SimRef {
    #[postgres(name = "id")]
    pub id: i32,
    #[postgres(name = "iccid")]
    pub iccid: iccid_type::Iccid,
}
#[derive(Debug)]
pub struct SimRefBorrowed {
    pub id: i32,
    pub iccid: iccid_type::Iccid,
}
impl From<SimRefBorrowed> for SimRef {
    fn from(SimRefBorrowed { id, iccid }: SimRefBorrowed) -> Self {
        Self {
            id,
            iccid: iccid.into(),
        }
    }
}
impl<'a> postgres_types::FromSql<'a> for SimRefBorrowed {
    fn from_sql(
        ty: &postgres_types::Type,
        out: &'a [u8],
    ) -> Result<SimRefBorrowed, Box<dyn std::error::Error + Sync + Send>> {
        let fields = match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => fields,
            _ => unreachable!(),
        };
        let mut out = out;
        let num_fields = postgres_types::private::read_be_i32(&mut out)?;
        if num_fields as usize != fields.len() {
            return std::result::Result::Err(std::convert::Into::into(format!(
                "invalid field count: {} vs {}",
                num_fields,
                fields.len()
            )));
        }
        let _oid = postgres_types::private::read_be_i32(&mut out)?;
        let id = postgres_types::private::read_value(fields[0].type_(), &mut out)?;
        let _oid = postgres_types::private::read_be_i32(&mut out)?;
        let iccid = postgres_types::private::read_value(fields[1].type_(), &mut out)?;
        Ok(SimRefBorrowed { id, iccid })
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        ty.name() == "sim_ref" && ty.schema() == "public"
    }
}
impl<'a> postgres_types::ToSql for SimRefBorrowed {
    fn to_sql(
        &self,
        ty: &postgres_types::Type,
        out: &mut postgres_types::private::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        let SimRefBorrowed { id, iccid } = self;
        let fields = match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => fields,
            _ => unreachable!(),
        };
        out.extend_from_slice(&(fields.len() as i32).to_be_bytes());
        for field in fields {
            out.extend_from_slice(&field.type_().oid().to_be_bytes());
            let base = out.len();
            out.extend_from_slice(&[0; 4]);
            let r = match field.name() {
                "id" => postgres_types::ToSql::to_sql(id, field.type_(), out),
                "iccid" => postgres_types::ToSql::to_sql(iccid, field.type_(), out),
                _ => unreachable!(),
            };
            let count = match r? {
                postgres_types::IsNull::Yes => -1,
                postgres_types::IsNull::No => {
                    let len = out.len() - base - 4;
                    if len > i32::MAX as usize {
                        return Err(Into::into("value too large to transmit"));
                    }
                    len as i32
                }
            };
            out[base..base + 4].copy_from_slice(&count.to_be_bytes());
        }
        Ok(postgres_types::IsNull::No)
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        if ty.name() != "sim_ref" {
            return false;
        }
        match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => {
                if fields.len() != 2 {
                    return false;
                }
                fields.iter().all(|f| match f.name() {
                    "id" => <i32 as postgres_types::ToSql>::accepts(f.type_()),
                    "iccid" => <iccid_type::Iccid as postgres_types::ToSql>::accepts(f.type_()),
                    _ => false,
                })
            }
            _ => false,
        }
    }
    fn to_sql_checked(
        &self,
        ty: &postgres_types::Type,
        out: &mut postgres_types::private::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        postgres_types::__to_sql_checked(self, ty, out)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct SubscriptionInfo {
    pub imsi: plain_types::Imsi,
    pub priority: plain_types::Priority,
}
#[derive(Debug)]
pub struct SubscriptionInfoBorrowed {
    pub imsi: plain_types::Imsi,
    pub priority: plain_types::Priority,
}
impl From<SubscriptionInfoBorrowed> for SubscriptionInfo {
    fn from(SubscriptionInfoBorrowed { imsi, priority }: SubscriptionInfoBorrowed) -> Self {
        Self {
            imsi: imsi.into(),
            priority: priority.into(),
        }
    }
}
impl<'a> postgres_types::FromSql<'a> for SubscriptionInfoBorrowed {
    fn from_sql(
        ty: &postgres_types::Type,
        out: &'a [u8],
    ) -> Result<SubscriptionInfoBorrowed, Box<dyn std::error::Error + Sync + Send>> {
        let fields = match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => fields,
            _ => unreachable!(),
        };
        let mut out = out;
        let num_fields = postgres_types::private::read_be_i32(&mut out)?;
        if num_fields as usize != fields.len() {
            return std::result::Result::Err(std::convert::Into::into(format!(
                "invalid field count: {} vs {}",
                num_fields,
                fields.len()
            )));
        }
        let _oid = postgres_types::private::read_be_i32(&mut out)?;
        let imsi = {
            let value: crate::FromBase<plain_types::Imsi, String> =
                postgres_types::private::read_value(fields[0].type_(), &mut out)?;
            value.0
        };
        let _oid = postgres_types::private::read_be_i32(&mut out)?;
        let priority = {
            let value: crate::FromBase<plain_types::Priority, i16> =
                postgres_types::private::read_value(fields[1].type_(), &mut out)?;
            value.0
        };
        Ok(SubscriptionInfoBorrowed { imsi, priority })
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        ty.name() == "subscription_info" && ty.schema() == "public"
    }
}
impl<'a> postgres_types::FromSql<'a> for SubscriptionInfo {
    fn from_sql(
        ty: &postgres_types::Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        <SubscriptionInfoBorrowed as postgres_types::FromSql<'a>>::from_sql(ty, raw).map(Self::from)
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        <SubscriptionInfoBorrowed as postgres_types::FromSql<'a>>::accepts(ty)
    }
}
impl<'a> postgres_types::ToSql for SubscriptionInfoBorrowed {
    fn to_sql(
        &self,
        ty: &postgres_types::Type,
        out: &mut postgres_types::private::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        let SubscriptionInfoBorrowed { imsi, priority } = self;
        let fields = match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => fields,
            _ => unreachable!(),
        };
        out.extend_from_slice(&(fields.len() as i32).to_be_bytes());
        for field in fields {
            out.extend_from_slice(&field.type_().oid().to_be_bytes());
            let base = out.len();
            out.extend_from_slice(&[0; 4]);
            let r = match field.name() {
                "imsi" => postgres_types::ToSql::to_sql(
                    crate::AsBase::<plain_types::Imsi, str>::from_ref(imsi),
                    field.type_(),
                    out,
                ),
                "priority" => postgres_types::ToSql::to_sql(
                    crate::IntoBase::<plain_types::Priority, i16>::from_ref(priority),
                    field.type_(),
                    out,
                ),
                _ => unreachable!(),
            };
            let count = match r? {
                postgres_types::IsNull::Yes => -1,
                postgres_types::IsNull::No => {
                    let len = out.len() - base - 4;
                    if len > i32::MAX as usize {
                        return Err(Into::into("value too large to transmit"));
                    }
                    len as i32
                }
            };
            out[base..base + 4].copy_from_slice(&count.to_be_bytes());
        }
        Ok(postgres_types::IsNull::No)
    }
    fn accepts(ty: &postgres_types::Type) -> bool {
        if ty.name() != "subscription_info" {
            return false;
        }
        match *ty.kind() {
            postgres_types::Kind::Composite(ref fields) => {
                if fields.len() != 2 {
                    return false;
                }
                fields.iter().all(|f| {
                    match f.name() {
                        "imsi" => {
                            <crate::AsBase<
                                plain_types::Imsi,
                                str,
                            > as postgres_types::ToSql>::accepts(f.type_())
                        }
                        "priority" => {
                            <crate::IntoBase<
                                plain_types::Priority,
                                i16,
                            > as postgres_types::ToSql>::accepts(f.type_())
                        }
                        _ => false,
                    }
                })
            }
            _ => false,
        }
    }
    fn to_sql_checked(
        &self,
        ty: &postgres_types::Type,
        out: &mut postgres_types::private::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        postgres_types::__to_sql_checked(self, ty, out)
    }
}
