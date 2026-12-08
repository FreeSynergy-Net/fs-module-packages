# TODO fs-module-packages

- [ ] PK-10a Offers from the module catalog: it serves the files of an entry (hash, size, signature, mirrors) and the kit hands a module a read link to a needed module; then replace `NoCatalog`
- [ ] PK-10b `package.running` served by fs-lib-package-command / fs-os-rpm (process list in fs-lib-system-program); until then update and removal refuse
- [ ] PK-10c The os door reads `version` as text of `software::Release` (fs-lib-package-command still parses `MAJOR.MINOR.PATCH`)
- [ ] PK-10d `package.state` of the contract (fs-kernel-interfaces `unreviewed/os-package-state`): serve it in fs-lib-package-command / fs-os-rpm, then the module's `OsObject::presence` and its `Presence` give way to the contract's; until then the rpm object never says absent and a first install refuses
- [ ] PK-10e Transactions and `Offer::requires` (after TX-4, TX-7, RQ-1b); until then an offer with requirements is refused
- [ ] PK-10f `verify`, `owner`, `relink`, `auto`; import of `installed.toml`, `updates.toml`; source name in the command
- [ ] PK-10g A VersionOrder of the catalog's standard instead of the strict one; settings profile for limits and kinds
- [ ] PK-10h Texts for the labels and reason keys
- [ ] FL-5 A `file` fetch object only for sources the person added as local
- [ ] INST-N3 What `-y` may answer in dnf, before the first real install
- [ ] Cargo.lock after the module kit with these crates is published
