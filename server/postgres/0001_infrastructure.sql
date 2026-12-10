-- ILSTA Care server metadata. Apply with a dedicated migration role after
-- reviewing retention, jurisdiction, backups and role grants for deployment.
-- The desktop never requires this database to start or operate offline.
BEGIN;

CREATE TABLE IF NOT EXISTS infrastructure_inbox (
    event_id uuid PRIMARY KEY,
    kind text NOT NULL CHECK (kind IN ('feedback_approved', 'crash_approved')),
    received_at timestamptz NOT NULL DEFAULT now(),
    payload_sha256 bytea NOT NULL CHECK (octet_length(payload_sha256) = 32),
    status text NOT NULL DEFAULT 'received' CHECK (status IN ('received', 'processing', 'processed', 'rejected'))
);

CREATE TABLE IF NOT EXISTS infrastructure_outbox (
    id uuid PRIMARY KEY,
    source_event_id uuid NOT NULL REFERENCES infrastructure_inbox(event_id),
    kind text NOT NULL CHECK (kind IN ('acknowledgement', 'triage_notification')),
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processing', 'delivered', 'failed')),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 20),
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (source_event_id, kind)
);

CREATE INDEX IF NOT EXISTS infrastructure_outbox_due
    ON infrastructure_outbox (next_attempt_at, created_at)
    WHERE status IN ('pending', 'failed');

CREATE TABLE IF NOT EXISTS infrastructure_audit (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_id uuid REFERENCES infrastructure_inbox(event_id),
    action text NOT NULL CHECK (action IN ('accepted', 'rejected', 'processed', 'deleted')),
    occurred_at timestamptz NOT NULL DEFAULT now()
);

COMMIT;
