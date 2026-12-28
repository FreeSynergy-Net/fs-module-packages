# fs-packages-install-plan

The plan of ONE install: the closed typed record the package service writes, the door signs and the install helper reads once.

- The text format `fs-install-plan/1` (TOML, closed keys, `format` first): `package`, `version`, `system`, `source`, `digest`, `staged`.
- `PlanDraft` renders it (the writer), `InstallPlan::read` takes the bytes of a plan the door verified (the reader). One equal refusal outward.
- The id of a plan is its content address, `fs_os_contract::PlanId::of_plan(bytes)`: the person approves exactly the bytes that were signed.

Written with AI help (Claude Sonnet 5.5).
