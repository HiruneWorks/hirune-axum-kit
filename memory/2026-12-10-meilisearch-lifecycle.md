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

- Formatting, four xtask tests, strict xtask Clippy, and `cargo xtask
  test-deployment` passed.
- The data-services fixture passed on PostgreSQL 19 with a disposable encrypted
  repository and a local migration binary. It checked full and differential
  backups, latest and point-in-time recovery, and an incremental backup from
  the same scheduler container during failed Meilisearch startup.
- A disposable adoption check reused a legacy Compose search volume and read
  the original document. A separate check ran the new `just` commands with
  only the selected service's settings and confirmed that database stop left
  search running.
- The fixtures used local Docker. No provider or deployment was changed.

## Remaining work

- Hosted release-image and two-node acceptance are tracked in
  [PR #78](https://github.com/HiruneWorks/hirune-axum-kit/pull/78).
