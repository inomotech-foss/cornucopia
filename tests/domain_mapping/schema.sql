-- Mapped to a custom Rust type via `types.domains`.
CREATE DOMAIN iccid AS text CHECK (value ~ '^[0-9]{19,20}$');

-- Left unmapped, to exercise the base-type fallback alongside the mapped domain.
CREATE DOMAIN sim_note AS text;

-- A domain is only visible as itself in row position when nested in a composite: a
-- bare `SELECT iccid FROM sims` reports the base type, since PostgreSQL resolves
-- domains in a query's output columns before describing them.
CREATE TYPE sim_info AS (
    iccid iccid,
    note sim_note
);

CREATE TABLE sims (
    id serial PRIMARY KEY,
    iccid iccid NOT NULL,
    note sim_note,
    info sim_info
);

-- A composite with no borrowed field at all: `id` is Copy, and `iccid` (nested, so it keeps
-- its true domain type - see above) is a mapped owned type. Its Borrowed/Params structs must
-- not declare a lifetime parameter that no field uses either.
CREATE TYPE sim_ref AS (
    id integer,
    iccid iccid
);

CREATE TABLE sim_refs (
    id serial PRIMARY KEY,
    value sim_ref
);

-- An array of a mapped domain reads back as the mapped type.
CREATE TABLE sim_batches (
    id serial PRIMARY KEY,
    iccids iccid[] NOT NULL
);

-- Mapped `via-base`: the Rust types implement no PostgreSQL traits and convert through the
-- base type instead.
CREATE DOMAIN imsi AS text CHECK (value ~ '^[0-9]{15}$');

CREATE DOMAIN priority AS smallint;

CREATE TYPE subscription_info AS (
    imsi imsi,
    priority priority
);

CREATE TABLE subscriptions (
    id serial PRIMARY KEY,
    imsi imsi NOT NULL,
    spare imsi,
    priority priority NOT NULL,
    info subscription_info
);

-- An array of a `via-base` mapped domain keeps its domain in row position, unlike a bare
-- domain column, so it reads back as the mapped type without an override.
CREATE TABLE subscription_groups (
    id serial PRIMARY KEY,
    imsis imsi[] NOT NULL,
    spares imsi[]
);
