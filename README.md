# fs-module-packages

Module packages: installed packages and install jobs.

## Crate `fs-packages-install-plan`

The plan of one install: the typed record the package service writes, the door signs and the install helper reads once, its text format and the plan id. See `crates/fs-packages-install-plan/README.md`.

## Crate `fs-package`

First part: the gates that decide whether an offer of the software catalog may be installed on this machine.

- `Gates::judge(offer, machine)` answers with `Admitted` (package, version, the one file) or with every reason why not.
- `Gates::standard(kinds, verifiers)` holds the five gates `coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported`, `unsigned`; `Gates::add` puts one more behind them. There is no way to build `Gates` without the five or to replace one.
- `Admitted` cannot be copied and borrows the offer it was judged on.
- The kinds that are installed or only announced are data (`Kinds`), handed in by whoever puts the module together.
- `fs:min-store` is compared with the version of this module package.
- From `Admitted` to the system's door: `Downloader::download` (fetch objects are handed in, one per scheme), `Downloaded::check` (the verifier of the signature kind; the bytes are read once and measured), `Checked::confirm` (the current offer is judged again, then the bytes go on the `Shelf`). Each step takes the value of the one before.
- No network object is in this crate.

## Crate `fs-package-service`

The module behind the module kit: `rows` (scope `package` or `job`), `single-record`, and `package.install`, `package.update`, `package.uninstall`, `job.cancel`. All four are for a person only. A change answers with the name of its job; the job says how it ended.

- The system is an `OsObject` chosen by what the host is (rpm first). The install command is built only from `Ready`.
- A first install only onto a name the system surely has nothing under; "could not find out" refuses. The state is read again right before the switch, for an update too.
- Update and removal only for what this module installed, only while it does not run; "cannot be asked" counts as running. An update only goes to a newer `MAJOR.MINOR.PATCH`.
- The offer comes from the module catalog over the read link a linked program hands in (`needs` catalog, `reads` `SoftwareOffer`), is read again right before the commit, and passes the gates `cell-matches-offer` and `no-downgrade`. Each job records where its offer came from. What the system has is asked with `package.state`.
- Today the real build still refuses in places: as its own service it has no read link (`catalog-offer-unreachable`), and the rpm object does not answer `package.running` yet (`running-unknown`).
- A first install brings what the catalog's `requires` names (components, same source, at most 8 packages) in ONE `dnf` run with our channel off and no weak dependencies; every file passes signature and hash before the system reads one. The page of an absent package names that set (`with`) and its row revision stands for it, or says why it cannot (`reason`); the install sends the revision back as `expect`, and another or none is refused (`set-changed`). Not built: updating a package that has requirements.

Not here: network, signature algorithms, trust of the catalog file, installing, release channels, texts, rights.

Not released and not published.

The rules are ported from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
