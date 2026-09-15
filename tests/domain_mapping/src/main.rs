use codegen::{
    queries::sims::{
        InsertSimParams, insert_sim, insert_sim_batch, insert_sim_ref, select_sim_batch,
        select_sim_iccid, select_sim_id_and_iccid, select_sim_ref, select_sims, update_sim_iccid,
    },
    types::SimInfoBorrowed,
    types::SimRefBorrowed,
};
use iccid_type::Iccid;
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
