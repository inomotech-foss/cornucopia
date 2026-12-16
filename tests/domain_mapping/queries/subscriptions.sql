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
