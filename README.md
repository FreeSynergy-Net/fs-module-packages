# fs-module-packages

Module packages: installed packages and install jobs.

## Crate `fs-package`

First part: the gates that decide whether an offer of the software catalog may be installed on this machine.

- `Gates::judge(offer, machine)` answers with `Admitted` (package, version, the one file) or with every reason why not.
- One gate is one object behind the trait `Gate`, kept in the one registry type: `coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported`, `unsigned`. These five are required; a registry without one admits nothing.
- `fs:min-store` is compared with the version of this module package.
- The way from `Admitted` to the system (download, verifier, stage, command) is written in the crate documentation; it is not built yet.

Not here: download, checking bytes, trust of the catalog file, installing, downgrade rule, release channels, texts, rights.

Not released and not published.

The rules are ported from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
