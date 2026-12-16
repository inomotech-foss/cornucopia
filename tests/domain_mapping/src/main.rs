use std::collections::BTreeSet;

use codegen::{
    queries::sims::{
        InsertSimParams, insert_sim, insert_sim_batch, insert_sim_ref, select_sim_batch,
        select_sim_iccid, select_sim_id_and_iccid, select_sim_ref, select_sims, update_sim_iccid,
    },
    queries::subscriptions::{
        count_subscriptions_by_imsi, delete_subscription_groups, delete_subscriptions,
        insert_subscription, insert_subscription_group, insert_unchecked_imsi,
        insert_unchecked_subscription_group, select_priority_by_imsi, select_subscription_groups,
        select_subscriptions,
    },
    types::SimInfoBorrowed,
    types::SimRefBorrowed,
    types::SubscriptionInfoBorrowed,
};
use iccid_type::Iccid;
use plain_types::{Imsi, Priority};
use postgres::{Client, Config, NoTls};

pub fn main() {
    let client = &mut Config::new()
        .user("postgres")
        .password("postgres")
        .host("127.0.0.1")
        .port(5435)
        .dbname("postgres")
        .connect(NoTls)
        .unwrap();

    test_mapped_and_unmapped_domains(client);
    test_row_override(client);
    test_row_override_with_copy_field(client);
    test_params_with_copy_field(client);
    test_composite_with_only_copy_and_mapped_fields(client);
    test_domain_array(client);
    test_via_base_round_trip(client);
    test_via_base_refuses_what_the_type_refuses(client);
    test_via_base_array(client);
    test_via_base_array_read(client);
    test_via_base_array_read_refuses_what_the_type_refuses(client);
}

// A mapped domain (`iccid`) is used by its configured Rust type, both as a parameter and,
// nested in a composite, as a row field. An unmapped domain (`sim_note`) falls back to its
// base type in both positions. Neither needs an explicit SQL cast.
pub fn test_mapped_and_unmapped_domains(client: &mut Client) {
    let params = InsertSimParams {
        iccid: Iccid("1234567890123456789".to_string()),
        note: "hello",
        info: SimInfoBorrowed {
            iccid: Iccid("9876543210987654321".to_string()),
            note: "nested",
        },
    };

    insert_sim()
        .bind(client, &params.iccid, &params.note, &params.info)
        .unwrap();

    let rows = select_sims().bind(client).all().unwrap();
    let row = rows.into_iter().next().unwrap();

    assert_eq!(row.iccid, "1234567890123456789");
    assert_eq!(row.note, "hello");
    assert_eq!(row.info.iccid, Iccid("9876543210987654321".to_string()));
    assert_eq!(row.info.note, "nested");
}

// PostgreSQL reports a plain `SELECT iccid FROM sims` column as its base type (text), never
// as the `iccid` domain: only a `col: domain_name` row override recovers the mapped type here.
pub fn test_row_override(client: &mut Client) {
    let iccids = select_sim_iccid().bind(client).all().unwrap();
    assert_eq!(iccids, vec![Iccid("1234567890123456789".to_string())]);
}

// A named (multi-field) row whose only non-`Copy` field is a mapped domain: this only compiles
// if the generated `SelectSimIdAndIccidBorrowed` doesn't declare an unused lifetime parameter.
pub fn test_row_override_with_copy_field(client: &mut Client) {
    let rows = select_sim_id_and_iccid().bind(client).all().unwrap();
    let row = &rows[0];
    assert_eq!(row.id, 1);
    assert_eq!(row.iccid, Iccid("1234567890123456789".to_string()));
}

// A named (multi-field) params struct whose only non-`Copy` field is a mapped domain: this only
// compiles if the generated `UpdateSimIccidParams` doesn't declare an unused lifetime parameter.
pub fn test_params_with_copy_field(client: &mut Client) {
    update_sim_iccid()
        .bind(client, &Iccid("1111111111111111111".to_string()), &1)
        .unwrap();

    let rows = select_sim_id_and_iccid().bind(client).all().unwrap();
    assert_eq!(rows[0].iccid, Iccid("1111111111111111111".to_string()));
}

// A composite whose fields are only Copy and a mapped domain: this only compiles if the
// generated `SimRefBorrowed` doesn't declare an unused lifetime parameter either.
pub fn test_composite_with_only_copy_and_mapped_fields(client: &mut Client) {
    let value = SimRefBorrowed {
        id: 42,
        iccid: Iccid("2222222222222222222".to_string()),
    };
    insert_sim_ref().bind(client, &value).unwrap();

    let rows = select_sim_ref().bind(client).all().unwrap();
    let row = &rows[0];
    assert_eq!(row.id, 42);
    assert_eq!(row.iccid, Iccid("2222222222222222222".to_string()));
}

// An array of a mapped domain is written from and read back as the mapped type.
pub fn test_domain_array(client: &mut Client) {
    let iccids = vec![
        Iccid("1234567890123456789".to_string()),
        Iccid("9876543210987654321".to_string()),
    ];
    insert_sim_batch().bind(client, &iccids).unwrap();

    let batches = select_sim_batch().bind(client).all().unwrap();
    assert_eq!(batches, vec![iccids]);
}

// A `via-base` mapped domain needs no PostgreSQL traits on its Rust type: it is written as a
// parameter, nullable or not, and read back from a row override and a composite field.
pub fn test_via_base_round_trip(client: &mut Client) {
    let imsi = Imsi::new("901289999900830").unwrap();
    let spare = Imsi::new("901289999900831").unwrap();
    let priority = Priority::new(2).unwrap();
    let info = SubscriptionInfoBorrowed {
        imsi: Imsi::new("901289999900832").unwrap(),
        priority: Priority::new(5).unwrap(),
    };

    insert_subscription()
        .bind(client, &imsi, &Some(spare.clone()), &priority, &info)
        .unwrap();
    insert_subscription()
        .bind(client, &imsi, &None, &priority, &info)
        .unwrap();

    let rows = select_subscriptions().bind(client).all().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].imsi, imsi);
    assert_eq!(rows[0].spare, Some(spare));
    assert_eq!(rows[0].priority, priority);
    assert_eq!(rows[0].info.imsi, info.imsi);
    assert_eq!(rows[0].info.priority, info.priority);
    assert_eq!(rows[1].spare, None);

    // A row query holds its parameters until it runs.
    let found = select_priority_by_imsi()
        .bind(client, &imsi, &None, &priority)
        .all()
        .unwrap();
    assert_eq!(found, vec![priority]);

    delete_subscriptions().bind(client).unwrap();
}

// Reading converts through `TryFrom`, so a stored value the Rust type refuses is an error
// rather than a value that breaks the type's invariant.
pub fn test_via_base_refuses_what_the_type_refuses(client: &mut Client) {
    insert_unchecked_imsi()
        .bind(client, &"123456789012345")
        .unwrap();

    let error = select_subscriptions().bind(client).all().unwrap_err();
    assert!(
        error.to_string().contains("error deserializing column"),
        "{error}"
    );

    delete_subscriptions().bind(client).unwrap();
}

// An array of a `via-base` mapped domain is written element by element through its base type.
// Slices, vectors, sets, nullable elements and a missing array all work.
pub fn test_via_base_array(client: &mut Client) {
    let imsi = Imsi::new("901289999900830").unwrap();
    let other = Imsi::new("901289999900831").unwrap();
    let priority = Priority::new(2).unwrap();
    let info = SubscriptionInfoBorrowed {
        imsi: Imsi::new("901289999900832").unwrap(),
        priority: Priority::new(5).unwrap(),
    };
    insert_subscription()
        .bind(client, &imsi, &None, &priority, &info)
        .unwrap();

    let count = |client: &mut Client, imsis: Option<&[Option<Imsi>]>, priorities: &[Priority]| {
        count_subscriptions_by_imsi()
            .bind(client, &imsis, &priorities)
            .one()
            .unwrap()
    };
    assert_eq!(count(client, Some(&[Some(imsi.clone()), None]), &[]), 1);
    assert_eq!(count(client, Some(&[Some(other)]), &[]), 0);
    assert_eq!(count(client, Some(&[]), &[priority]), 1);
    assert_eq!(count(client, None, &[Priority::new(3).unwrap()]), 0);
    let priorities = BTreeSet::from([priority, Priority::new(3).unwrap()]);
    let by_set = count_subscriptions_by_imsi()
        .bind(client, &None::<Vec<Option<Imsi>>>, &priorities)
        .one()
        .unwrap();
    assert_eq!(by_set, 1);

    delete_subscriptions().bind(client).unwrap();
}

// An array of a `via-base` mapped domain reads back as the mapped type, with nullable
// elements and a nullable array too.
pub fn test_via_base_array_read(client: &mut Client) {
    let imsi = Imsi::new("901289999900830").unwrap();
    let other = Imsi::new("901289999900831").unwrap();
    insert_subscription_group()
        .bind(
            client,
            &[imsi.clone(), other.clone()],
            &Some(vec![None, Some(imsi.clone())]),
        )
        .unwrap();
    insert_subscription_group()
        .bind(client, &Vec::<Imsi>::new(), &None::<Vec<Option<Imsi>>>)
        .unwrap();

    let rows = select_subscription_groups().bind(client).all().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].imsis, vec![imsi.clone(), other]);
    assert_eq!(rows[0].spares, Some(vec![None, Some(imsi)]));
    assert!(rows[1].imsis.is_empty());
    assert_eq!(rows[1].spares, None);

    delete_subscription_groups().bind(client).unwrap();
}

// Each element converts through `TryFrom`, so one the Rust type refuses fails the read.
pub fn test_via_base_array_read_refuses_what_the_type_refuses(client: &mut Client) {
    insert_unchecked_subscription_group()
        .bind(client, &"123456789012345")
        .unwrap();

    let error = select_subscription_groups().bind(client).all().unwrap_err();
    assert!(
        error.to_string().contains("error deserializing column"),
        "{error}"
    );

    delete_subscription_groups().bind(client).unwrap();
}
