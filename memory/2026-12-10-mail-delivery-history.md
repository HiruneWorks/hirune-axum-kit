# 2026-12-10 — Administrator mail delivery history

## Changes

- Keep delivery purpose, masked recipient, SMTP acceptance, and skips with
  the existing PostgreSQL job. The worker still uses the encrypted delivery
  payload from the identity transaction.
- Expose cursor-paginated list and detail APIs to global administrators.
  Join live job state and attempt information by delivery UUID.
- Register the purpose enum in schema verification and publish the new routes
  in the generated OpenAPI contract.

## Decisions and constraints

- Store metadata for the job retention window. An authentication payload can
  expire while its history remains available.
- Current administrator authority controls every read. Public authentication
  responses retain their existing shape and enumeration protections.
- History starts with newly registered mail. Future invitation flows can
  associate their delivery UUID with a product-specific response.

## Validation

- Generated the OpenAPI document and checked the locked workspace build.
- Passed the local `just test-process` suite with the real SMTP fixture and
  persisted acceptance for the password-change delivery.
- Local `just check`, `just test-db`, and `just test-api` passed. The database
  suite ran independently after a Windows executable lock interrupted the
  first attempt.
- The GitHub file fixture hit a host port allocation race during startup.
  The fixture now lets Docker allocate its loopback ports when containers
  start. [PR #79](https://github.com/HiruneWorks/hirune-axum-kit/pull/79) records
  hosted verification.
- CodeQL reported the shared literal test credential when the new API test
  used it. Test executables now generate their fixture credential at runtime.

## Remaining work

- Connect any future invitation flow to its delivery record and its own
  authorization rules.
