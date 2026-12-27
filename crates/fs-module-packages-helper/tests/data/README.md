# Fixtures of the end-to-end row

Made with the real GnuPG by `fs-core-door-signing/tests/data/make-plan-fixtures.sh` (the door's fixture script) from `plan.bin`, the plan the writer
(`PlanDraft`) renders for the package `tasks` 1.2.3 with the SHA-256 of the bytes `package bytes`:

- `plan.bin` the plan, `plan.sig.hex` its detached signature (hex), `plan.id` its id (SHA-256 over `fs-install-plan/1`, a zero byte and the bytes).
- `key-p.pub.hex` and `key-p.fingerprint` the made-up key of the role `plan`.

The key is made up for this row and signs nothing else. `tests/end_to_end.rs` checks that the writer renders exactly `plan.bin` and that the id is `PlanId::of_plan`.
