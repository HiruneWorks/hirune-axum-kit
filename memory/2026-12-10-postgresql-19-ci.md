# 2026-12-10 — PostgreSQL 19 CI compatibility

## Changes

- Use the PostgreSQL image's `PGDATA` path for pgBackRest. Require
  pgBackRest 2.60.1 or later.
- Use PostgreSQL 19 in the logical backup tools and in the native ARM64
  application and two-node Kubernetes fixtures.
- Keep Dependabot updates within the PostgreSQL major version. Review the
  database migration and recovery procedure together for each major upgrade.

## Decisions and constraints

- Deployment examples use the placeholder release tag `19.0-1`.
- Existing PostgreSQL 18 clusters need a database migration before they use
  the PostgreSQL 19 image. PostgreSQL 18 physical backups need a PostgreSQL 18
  recovery image.

## Validation

- Built the PostgreSQL and Compose verification images on AMD64. Verified a
  PostgreSQL 19 logical dump and restore and the PostgreSQL 19 pgBackRest path.
- Ran `python -u compose/data-services/verify.py` with the built PostgreSQL image
  and a local migration executable. Encrypted full and differential backups,
  WAL archiving, the read-only scheduler, latest recovery, point-in-time
  recovery, and retained state after service replacement passed. The fixture
  used a disposable local repository.
- Formatting, `just test-deployment`, `actionlint`, and Python parsing passed.

## Remaining work

- The [PR #76 checks](https://github.com/HiruneWorks/hirune-axum-kit/pull/76/checks)
  track hosted release-image and native ARM64 acceptance.
