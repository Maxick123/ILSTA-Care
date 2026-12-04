-- Server-side metadata only. Free-form text and attachments remain local
-- until an authenticated API with explicit consent and retention is built.
BEGIN;

CREATE TABLE IF NOT EXISTS feedback_review (
    report_id uuid PRIMARY KEY,
    event_id uuid NOT NULL UNIQUE REFERENCES infrastructure_inbox(event_id),
    report_sha256 bytea NOT NULL CHECK (octet_length(report_sha256) = 32),
    status text NOT NULL DEFAULT 'received'
        CHECK (status IN ('received', 'triage', 'resolved', 'rejected')),
    created_at timestamptz NOT NULL DEFAULT now(),
    reviewed_at timestamptz,
    CHECK (reviewed_at IS NULL OR reviewed_at >= created_at)
);

CREATE INDEX IF NOT EXISTS feedback_review_status_created
    ON feedback_review (status, created_at);

COMMIT;
