# Checklist of fs-packages-install-plan

- [ ] 27.12. N1: the doc of `PlanRefusalReason::WrongPlanId` says "the `plan_id` of the file"; the file has no such key any more (the id is the content address given to `read`): reword it to "the id given to `read` is not the id of the bytes".
- [ ] 27.12. N3: the render of a plan compares the WHOLE record (every key), not only the keys it needs: say it in the doc and keep a row for a record that differs in one key only.
- [ ] 27.12. N4: the scope of the three-part `Version` (what a plan may carry: major.minor.patch only, no pre-release) is written in the doc of the version key, with a row for a four-part and a pre-release text.
