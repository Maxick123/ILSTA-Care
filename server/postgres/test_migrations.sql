-- Run only against an ephemeral, empty PostgreSQL database.
BEGIN;
DO $$ BEGIN
  IF current_setting('server_version_num')::int < 150000 THEN
    RAISE EXCEPTION 'PostgreSQL 15+ required';
  END IF;
  IF to_regclass('infrastructure_inbox') IS NULL OR to_regclass('infrastructure_outbox') IS NULL
     OR to_regclass('infrastructure_audit') IS NULL OR to_regclass('feedback_review') IS NULL THEN
    RAISE EXCEPTION 'A migration was not applied';
  END IF;
END $$;

INSERT INTO infrastructure_inbox (event_id, kind, payload_sha256)
VALUES ('00000000-0000-0000-0000-000000000001', 'feedback_approved', decode(repeat('ab', 32), 'hex'));
INSERT INTO infrastructure_inbox (event_id, kind, payload_sha256)
VALUES ('00000000-0000-0000-0000-000000000001', 'feedback_approved', decode(repeat('ab', 32), 'hex'))
ON CONFLICT (event_id) DO NOTHING;
INSERT INTO feedback_review (report_id, event_id, report_sha256)
VALUES ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001', decode(repeat('ab', 32), 'hex'));
DO $$ BEGIN
  IF (SELECT count(*) FROM infrastructure_inbox WHERE event_id = '00000000-0000-0000-0000-000000000001') <> 1
     OR (SELECT count(*) FROM feedback_review) <> 1 THEN
    RAISE EXCEPTION 'Idempotent insert or review metadata failed';
  END IF;
END $$;
ROLLBACK;
