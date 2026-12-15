# TODO fs-module-packages

- [x] 2026-12-08 PK-10a Offers from the module catalog: it serves the files of an entry (hash, size, signature, mirrors) and the kit hands a module a read link to a needed module; then replace `NoCatalog`
- [ ] PK-10b `package.running` served by fs-lib-package-command / fs-os-rpm (process list in fs-lib-system-program); until then update and removal refuse
- [ ] PK-10c The os door reads `version` as text of `software::Release` (fs-lib-package-command still parses `MAJOR.MINOR.PATCH`)
- [x] 2026-12-08 PK-10d `package.state` of the contract (fs-kernel-interfaces `unreviewed/os-package-state`): serve it in fs-lib-package-command / fs-os-rpm, then the module's `OsObject::presence` and its `Presence` give way to the contract's; until then the rpm object never says absent and a first install refuses
- [ ] PK-10e Transactions and `Offer::requires` (after TX-4, TX-7, RQ-1b); until then an offer with requirements is refused
- [ ] PK-10f `verify`, `owner`, `relink`, `auto`; import of `installed.toml`, `updates.toml`; source name in the command
- [ ] PK-10g A VersionOrder of the catalog's standard instead of the strict one; settings profile for limits and kinds
- [ ] PK-10h Texts for the labels and reason keys
- [ ] FL-5 A `file` fetch object only for sources the person added as local
- [ ] INST-N3 What `-y` may answer in dnf, before the first real install
- [ ] L-3 follow-up: move `Requirements`, `Capability`, `Requirement` from fs-os-rpm into the contract (fs-kernel-interfaces) so an MSI object can implement them too (the requires question itself is done: `needs <name>` before root)
- [ ] Cargo.lock after the module kit with these crates is published
- [ ] CO-5a Pins before a tag: fs-os-rpm, fs-lib-package-command, fs-signing-openpgp and the module kit on ONE contract revision; then the manifest `[patch]` goes
- [ ] CO-5b The signature does not bind the cell yet: a lying link could name another file signed by a trusted key (TUF targets metadata)
- [ ] CO-5c The os door gets a version of `MAJOR.MINOR.PATCH` only from `package.state`; a distribution version reads as unknown and blocks the update
- [ ] L-2a `may` ignores the caller: an AI/bot seat sees install offered though the door refuses it; compute `may` with the caller's rights, here and in `offered_on`
- [ ] L-2b The `not-ours` version is a machine fact that AI seats can see; same card as L-2a (what a seat may see follows its rights)
- [ ] 15.12. Rollback (cut gap 1/2): the service side sends `package.restore` and keeps the words `restored` / `restore-failed` (unit tests for the words); open: (a) no backend serves `package.restore` yet (C3 flips the key to served with fs-os-rpm, dnf history undo), so a failed record write ends `restore-failed` today; (b) a door test of the whole path needs a record store that fails once; (c) cleanup after a failed install inside `package.install` is the backend's job (answer says whether the system was left clean), not read by the service yet.
