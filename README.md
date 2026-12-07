# fs-module-packages

Module packages: installed packages and install jobs.

## Crate `fs-package`

First part: the gates that decide whether an offer of the software catalog may be installed on this machine.

- `Gates::judge(offer, machine)` answers with `Admitted` (package, version, the one file) or with every reason why not.
- `Gates::standard(kinds, verifiers)` holds the five gates `coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported`, `unsigned`; `Gates::add` puts one more behind them. There is no way to build `Gates` without the five or to replace one.
- `Admitted` cannot be copied and borrows the offer it was judged on.
- The kinds that are installed or only announced are data (`Kinds`), handed in by whoever puts the module together.
- `fs:min-store` is compared with the version of this module package.
- The way from `Admitted` to the system (download, verifier, stage, command) is written in the crate documentation; it is not built yet.

Not here: download, checking bytes, trust of the catalog file, installing, downgrade rule, release channels, texts, rights.

Not released and not published.

The rules are ported from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
