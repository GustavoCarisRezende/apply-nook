-- Batches ("lotes") of agent requests: the draft and the profile suggestions that one agent sends
-- for one application share a batch id while at least one of them is pending. The agent is told
-- once when every request of the batch has been answered; `batch_acknowledged_at` records that it
-- has seen the result (wait_for_batch, or a new draft).
ALTER TABLE notifications ADD COLUMN batch_id TEXT;
ALTER TABLE notifications ADD COLUMN batch_acknowledged_at TEXT;
CREATE INDEX notifications_by_batch ON notifications(batch_id);
