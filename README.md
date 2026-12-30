# fs-module-packages

Module packages: installed packages and install jobs.

## Crate `fs-package`

First part: the gates that decide whether an offer of the software catalog may be installed on this machine.

- `Gates::judge(offer, machine)` answers with `Admitted` (package, version, the one file) or with every reason why not.
- `Gates::standard(kinds, verifiers)` holds the five gates `coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported`, `unsigned`; `Gates::add` puts one more behind them. There is no way to build `Gates` without the five or to replace one.
- `Admitted` cannot be copied and borrows the offer it was judged on.
- An offer names the offers it requires (`OfferView::requires`, offer ids). `Closure::resolve(offer, lookup)` collects the offer and everything it requires, transitively, in a stable dependency order; cycles are legal (one group, the whole closure is one install); more than 32 members (the steps of one plan) is `closure-too-large`, a name the source does not know is `requirement-not-offered`. `Closure::judge` asks the gates about every member (`requirement-gate-refused` names the member and its first gate).
- The kinds that are installed or only announced are data (`Kinds`), handed in by whoever puts the module together.
- `fs:min-store` is compared with the version of this module package.
- From `Admitted` to the system's door: `Downloader::download` (fetch objects are handed in, one per scheme), `Downloaded::check` (the verifier of the signature kind; the bytes are read once and measured), `Checked::confirm` (the current offer is judged again, then the bytes go on the `Shelf`). Each step takes the value of the one before.
- No network object is in this crate.


## Crate `fs-package-core-service`

The package host as a module of the module host (word `package.install`).

- `Installer::install(call, name)` installs the offer WITH its closure: every member is judged, staged and checked (signed by a trusted key, the digest its own offer names); one member failing means no plan and no file. By plan, ONE `InstallPlan` (format `fs-install-plan/2`) holds one install step per member in closure order and carries ONE signature of the person; the install helper runs it as ONE transaction. `Installed` lists every member (name, version, digest) and the plan id.
- The proof row `tests/people_plan.rs` (ignored) writes the plan of the people closure from real released files and prints the one `dnf5 install` it maps to.
