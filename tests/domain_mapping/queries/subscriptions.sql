--! insert_subscription (spare?)
INSERT INTO subscriptions (imsi, spare, priority, info)
VALUES (:imsi, :spare, :priority, :info);

--! select_subscriptions: (imsi: imsi, spare?: imsi, priority: priority, info)
SELECT imsi, spare, priority, info FROM subscriptions ORDER BY id;

--! select_priority_by_imsi (spare?): (priority: priority)
SELECT priority FROM subscriptions
WHERE imsi = :imsi::imsi AND spare IS NOT DISTINCT FROM :spare::imsi AND priority = :priority::priority;

-- Passes the domain's check but not the Rust type's.
--! insert_unchecked_imsi
INSERT INTO subscriptions (imsi, priority) VALUES (:imsi::text, 1);

--! delete_subscriptions
DELETE FROM subscriptions;

-- An array of a `via-base` mapped domain is written through its base type, with nullable
-- elements and a nullable array for `imsis`, and a plain one over a `Copy` base for
-- `priorities`.
--! count_subscriptions_by_imsi (imsis?[?])
SELECT count(*) FROM subscriptions
WHERE imsi = ANY(:imsis::imsi[]) OR priority = ANY(:priorities::priority[]);

--! insert_subscription_group (spares?[?])
INSERT INTO subscription_groups (imsis, spares) VALUES (:imsis, :spares);

--! select_subscription_groups: (spares?[?])
SELECT imsis, spares FROM subscription_groups ORDER BY id;

-- Passes the domain's check but not the Rust type's.
--! insert_unchecked_subscription_group
INSERT INTO subscription_groups (imsis) VALUES (ARRAY[:imsi::text]::imsi[]);

--! delete_subscription_groups
DELETE FROM subscription_groups;
