# fs-module-packages

Module packages: installed packages and install jobs.

## Crate `fs-package`

First part: the gates that decide whether an offer of the software catalog may be installed on this machine.

- `Gates::judge(offer, machine)` answers with `Admitted` (package, version, the one file) or with every reason why not.
- `Gates::standard(kinds, verifiers)` holds the five gates `coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported`, `unsigned`; `Gates::add` puts one more behind them. There is no way to build `Gates` without the five or to replace one.
- `Admitted` cannot be copied and borrows the offer it was judged on.
- The kinds that are installed or only announced are data (`Kinds`), handed in by whoever puts the module together.
- `fs:min-store` is compared with the version of this module package.
- From `Admitted` to the system's door: `Downloader::download` (fetch objects are handed in, one per scheme), `Downloaded::check` (the verifier of the signature kind; the bytes are read once and measured), `Checked::confirm` (the current offer is judged again, then the bytes go on the `Shelf`). Each step takes the value of the one before.
- No network object is in this crate.

