#!/usr/bin/env bash
# Run in the one-shot bootstrap container with --entrypoint bash; no credentials printed.
set -euo pipefail
runtime=$(cat /run/secrets/notes_runtime_password)
migrator=$(cat /run/secrets/notes_migrator_password)
identity=$(cat /run/secrets/rauthy_db_password)
run() { local password=$1 user=$2 db=$3; shift 3; PGPASSWORD="$password" psql -X -q -v ON_ERROR_STOP=1 -h postgres -U "$user" -d "$db" "$@"; }
run "$migrator" notes_migrator notes_service -f /tests/constraints.sql
# NOTE-04 permits administration only; content and privileged identity columns remain restricted.
[[ $(run "$runtime" notes_runtime notes_service -Atc 'SELECT count(*) FROM public._sqlx_migrations WHERE success') == 9 ]]
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT NOT has_schema_privilege(current_user,'public','CREATE') AND NOT has_database_privilege(current_user,current_database(),'TEMP') AND has_table_privilege(current_user,'public.users','SELECT') AND NOT has_column_privilege(current_user,'public.users','enabled','UPDATE') AND NOT has_column_privilege(current_user,'public.users','subject','UPDATE') AND NOT has_table_privilege(current_user,'public.audit_events','SELECT,UPDATE,DELETE,TRUNCATE') AND NOT has_table_privilege(current_user,'public.resources','SELECT,INSERT,UPDATE,DELETE,TRUNCATE')") == t ]]
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT NOT has_function_privilege(current_user,'public.valid_note_content(text,jsonb)','EXECUTE')") == t ]]
expect_denied() { if run "$@" >/dev/null 2>&1; then echo 'Unexpected database access' >&2; exit 1; fi; }
expect_denied "$runtime" notes_runtime notes_service -c 'CREATE TABLE public.forbidden(id int)'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.notes'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.users SET enabled=true WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.users SET subject=subject WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public.audit_events WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.share_recipients'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public._sqlx_migrations'
expect_denied "$runtime" notes_runtime rauthy -c 'SELECT 1'
expect_denied "$migrator" notes_migrator rauthy -c 'SELECT 1'
expect_denied "$identity" rauthy_service notes_service -c 'SELECT 1'
run "$identity" rauthy_service rauthy -c 'SELECT 1'
echo 'PASS: PostgreSQL constraints, runtime restrictions and identity database isolation'
