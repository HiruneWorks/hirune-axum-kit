# 2026-12-10 — Independent Meilisearch lifecycle

## Changes

- The `data-services-*` commands select a PostgreSQL and pgBackRest Compose
  stack. The `meilisearch-*` commands select the standalone search Compose file.
- The search profile uses an environment-specific version or digest. The
  default named volume still resolves to `<project>_meilisearch_data`.
- The acceptance fixture fails search startup and checks that the same backup
  scheduler container can take an incremental backup during the outage.

## Decisions and constraints

- Keep the former Compose project, service name, and default volume name so
  an existing deployment can reuse its indexed data.
- Existing environments select the search image that matches their current
  volume. Search rebuilds can use an explicit new volume and retain the
  previous volume for rollback.

## Validation

- The work starts from PostgreSQL 19 compatibility on `main` at `24d1132`.
- Repository and disposable service checks are tracked in the pull request.

## Remaining work

- Confirm the branch's container and recovery checks.
