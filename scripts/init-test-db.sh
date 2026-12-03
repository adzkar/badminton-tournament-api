#!/bin/sh
set -eu

# The official PostgreSQL image executes this once while initializing a fresh data volume.
# Create the database used by the disposable-schema integration harness.
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<'SQL'
SELECT format('CREATE DATABASE tournament_test_db OWNER %I', current_user)
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'tournament_test_db')\gexec
SQL
