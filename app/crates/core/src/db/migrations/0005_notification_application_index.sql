-- Lookups of what waits for the person on one application (workflow block, batches) read the
-- notifications of an application. This migration also moves the schema version, so a running MCP
-- service that does not know the profile-interview suggestion kinds stops cleanly ("unavailable")
-- until the desktop updates it, instead of failing on a notification it cannot read.
CREATE INDEX notifications_by_application ON notifications(application_id, state);
