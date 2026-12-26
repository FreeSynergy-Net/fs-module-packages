# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## Unreleased

- Changed (`fs-module-packages-programs`, local, not published; written with AI help, Claude Opus 5.5): a hello of the workflow host never waits for a running job. A job keeps the ONE lock across the system install (which can wait minutes for a password; not narrowed, a sync between the install and the record would race with the job); `Reconcile::on_hello` answers `Reconciled::Busy` and leaves the flag "a sync is asked" in `JobLock`, and the job sends exactly that one sync when it releases the lock; `Journal::drain` on its own is `DrainFailure::Busy` instead of waiting. The hello spacing is checked and set in one step in the lock (`JobLock::claim_hello`), so of two hellos at the same moment exactly one sends the sync. A table that needs more pages than the bounds allow sends no page and is the typed outcome `Reconciled::Notice` with `Notice::TooManyPages { packages, capacity }` (`Cause::TableTooLarge` is gone). The default pages of a sync are 128 (capacity 1920 packages), and `Bounds::new` refuses a capacity below `LEAST_CAPACITY` (1000). `ParentCall` has private fields and is built only by `ParentCall::of(&impl VerifiedCall)` from a call the door verified (kit: `kit::VerifiedFake`). Rows: a hello during a job is busy and its sync follows the job once (mutants: the hello waits, the flag is lost), two hellos at once send one sync (mutant: check and set apart), a table over the capacity is a notice and sends nothing (mutant: the cut table is sent), the capacity check, a parent carries exactly the verified call and actor.
- Changed (`fs-module-packages-system`, test only): `tests/kit_only_in_dev.rs` covers every crate of the workspace with a feature named `kit`: none is a default feature, and no crate takes one through a normal or build dependency (also a dependency table or a feature that names `<crate>/kit`). Written with AI help, Claude Opus 5.5.
- (written with AI help, Claude Sonnet 5.5; security class) `fs-module-packages-system`: `InstallPlan` (package, version, package system, sha256 digest, the staged file as a `PrivatePath`, the detached signature as `DetachedSignature` of 1 byte to 64 KiB, and its `SignatureKind`, never `none`): the record the package service writes and the install helper reads once. Typed values only: NO argument list and NO free text (the helper builds the arguments itself from the reviewed flags of the kind, so a plan written by a service cannot add a flag), and the signature travels with the plan because the helper verifies the file where it uses it. No I/O in this module; tests: the bounds of the signature, the debug shows only its length, a signed package has a plan with exactly its values, an unsigned package has none, and only `rpm` has a plan (`deb` and every other package system, own-files included, is refused: `dpkg -i` verifies no signature at root, and for rpm the guard against a swap after the helper's early check is rpm's own verification at root, which the helper must request explicitly and never switch off). The tests lie in `tests/install_plan.rs` (feature `kit`) and use the folder below the test binary, never /tmp.
- Added: crate `fs-module-packages-rpm` 0.1.0 (local, not published): the package kind `rpm` as a `PackageSystem` over `rpm` and `dnf`, ported from `fs-os-rpm` 0.4.0. Elevated runs are typed (`install -y --setopt=... -- <file>`, `remove -y -- <name>`), the flags are one reviewed list, `dnf` is proved by the system crate on every run (`/usr/bin/dnf5`, `/usr/bin/dnf-3`), a run starts only while the rpm db trusts the pinned key (`key-missing`) and a run that timed out is refused. Stricter than the old kind: the pin is required, weak dependencies are never taken, `--` stands before every name. Not ported: the repositories-off list of the sealed run, the `/proc` running question (the host's), the command door (CHECKLIST card 14). Tests: the rows of the old kind and the security rows. AI help: Written with AI help, Claude Sonnet 5.5.
- Added: `fs-module-packages-rpm` repository guard (CHECKLIST card 14 (b)): `Rpm::switching_off(Vec<RepoId>)`; before an install the kind asks `dnf repolist --all` as the person and switches off (`Argument::DisableRepo`, before `--`) only the listed ids of the host's list; a query that cannot be asked installs nothing. Tests: known ids only, flags before the marker in list order, a system without the repository, a failed query runs nothing as root, an empty list asks nothing, an id is never an option. Written with AI help, Claude Sonnet 5.5.
- Added: crate `fs-module-packages-deb` 0.1.0 (local, not published): the package kind `deb` as a `PackageSystem` over `dpkg` and `apt-get`, ported from `fs-format-deb`. Elevated runs are typed (`install -y --no-remove -- <file>`, `remove -y -- <name>`), the flags are one reviewed list, `apt-get` is proved by the system crate on every run, and a run that timed out is refused. Tests: the 8 rows of the old kind and the security rows in `src/tests_security.rs`. AI help: Written with AI help, Claude Sonnet 5.5.
- Added: the new crate `crates/fs-module-packages-own-files` (0.1.0, not published): the own-files (tar.gz) package kind as a `PackageSystem` of `fs-module-packages-system`, name `own-files` (the old kind of the frozen OS crate was `tar-gz`). Moved from `fs-format-targz` (the install side: ledger, list of files, owner, verify, remove, the switch); the reading of the archive is now `fs_format_targz::read` of the format package, so the install is stricter than before: a path named twice or below a file, a second gzip member, a tar without end marker, a name with an invisible direction mark or a control character, and a wrapper folder that is not named exactly after the package are refused (all in the reader). A file that is there is never overwritten (`create_new`). `OwnFiles::new` returns a refusal and never panics. Rows: the ported rows of the old crate (install, update, way back, kept tree changed, damaged ledger, withdrawal at every look, list of files, verify, owner, remove, hostile entries) plus rows for the reader's refusals on the install side, the facts of the contract (name, no prepare, no manager at work, fail-closed defaults) and "never asks the person". Working version, only lightly tested, may change. Written with AI help (Claude Sonnet 5.5).
- Added: `fs-module-packages-own-files` answers `files()`, `origin()` and `launchable()` from its own ledger instead of the fail-closed defaults. `files()`: the real absolute paths of the active version (scope `ThisUser`); nothing installed is `NotFound`; a missing or damaged list is `CannotProve`, never an empty list. `origin()`: the fingerprint that vouched for the file at install (and the source as repository hint when it is a plain id); `Unknown` for a package without a list or a list made afterwards. `launchable()`: at most one program, `bin/<name>` or the only runnable file directly in `bin`, only a regular file (no link on the way) inside the package's own versioned folder, owned by the person, runnable and not writable by group or others; none on Windows. A path of the list that is absolute or has a part that is not a normal name (`..`, `.`, empty, root, drive) makes the ledger damaged for `files()` and `launchable()` (`CannotProve("ledger-damaged")`) and is never read by `verify`; a list file over 8 MiB is refused as damaged. New dependency (unix): `rustix` (`geteuid`). `at_work` and `kept` are unchanged. Written with AI help (Claude Sonnet 5.5).

## 0.6.2

Working version, only lightly tested, may change. User feedback on the installer window.

- Fixed: the check for "is a newer release offered" (Update button) no longer relies on the catalog listing the newest release first: one release that is not older or equal is enough. Test: an older release listed before the newest keeps the Update button. AI help: Written with AI help, Claude Sonnet 5.5.
- Changed (user feedback on the installer window): a program that is up to date has no Update button any more: the row of an installed package leaves `package.update` out of `may` when the source it came from offers no newer release (anything that cannot be decided keeps the button; the door and the update check still refuse with their reason). The buttons are smaller: the words are `Update` and `Remove` (`Aktualisieren`, `Entfernen`) instead of "Update selected package" / "Remove selected package"; texts repacked. Tests: up to date has no Update, a newer offer brings it back. AI help: Written with AI help, Claude Sonnet 5.5.
- Changed: `fs-components-mf2` / `fs-components-words` became `fs-kernel-mf2` / `fs-kernel-words` 0.17.1 (components 0.18.0); behaviour unchanged. AI help: Written with AI help, Claude Sonnet 5.5.

## 0.6.1

- Fixed: the Installed page and the whole install group were missing on a machine with the person module because packages 0.6.0 never got its owner: the shell asked person for the form `me`, which person serves as `me@1.0.0` (answer 404 `form-source-unknown-form`, then `owner-unreachable 503`). Moved to fs-kernel-service-shell 0.16.1, which asks for `me@1.0.0`. Proven in a clean container with the channel person 0.8.0 and with person 0.9.0: packages answers its heartbeat and reads its rows form. Written with the help of Claude Sonnet 5.5 (Anthropic).
- Needs the starter 0.15.8 or newer: since fs-rpc 0.16.0 the beat file of a Unix socket is `<module>.sock.beat` (before `<module>.beat`), and a starter 0.15.7 or older does not see a heartbeat of a service on this family (this showed as `cause=heartbeat`). Written with the help of Claude Sonnet 5.5 (Anthropic).

## 0.6.0

- Changed (breaking, pre-V1 working version, only lightly tested, may change): moved to the 0.9 contract family (fs-kernel-interfaces, fs-kernel-catalogs, fs-kernel-module 0.9.0; fs-kernel-signing 0.8.7; fs-kernel-types 0.2.6; fs-rpc 0.17.0; fs-kernel-rights, fs-kernel-service-kit, fs-kernel-service-shell 0.16.0; fs-lib-package-command 0.5.0; fs-os-rpm 0.4.0; fs-signing-openpgp 0.4.0). The dependency fs-person-service is gone: `installation_source` comes from fs-kernel-service-shell 0.16.0.
- Changed (breaking, kit): fs-rpc 0.17.0, fs-kernel-rights, fs-kernel-service-shell and fs-kernel-service-kit 0.16.0 (all on fs-kernel-interfaces 0.9.0). The commands are read with `ModuleCatalog::parse` (`read_commands` is gone); `catalog/commands.json` has `catalog_version` 1.0.0 and the help of each command is a text name (`packages.help.<command>`, en and de in `texts/`, repacked); data folders are made with `PrivateDataDir::prepare`; tests use `fs_kernel_way::Caller::made_up` and the place of a test socket is a `Reach` on the Unix way. AI help: Written with AI help, Claude Sonnet 5.5.
- Fixed: the Installed page of a machine with many programs took 9 seconds because the origin question started dnf once per package; with fs-os-rpm 0.4.0 the listing no longer starts dnf per package. The parallel stopgap of 0.5.1 is deleted (the list asks sequentially again).

## 0.5.1

Working version, only lightly tested, may change.

- Fixed: the Installed page took 9 s on a machine with many programs and showed no entries (the host gives a read 10 s): the list of packages installed outside this module asks the system in parallel (at most 8 threads over chunks of the rows, the order of the catalog kept). Tests in `outside_guard_tests.rs` (40 rows of 20 ms questions; at most 8 and more than 1 question at once). A stopgap, see the CHECKLIST card "parallel origin questions are a stopgap". AI help: Written with AI help, Claude Sonnet 5.5.
- Added (guard test): the outside list is bounded to a constant number of questions per offered row: with 200 fake offers, all present, the OS object gets at most one `package.state` and one `package.origin` per row and no other kind of question; more than 200 offered names are refused (nothing listed, never cut). Tests in `outside_guard_tests.rs`. A batch question for all rows is the open card K1b. AI help: Written with AI help, Claude Sonnet 5.5.
- Checked (cards INST-S25, INST-S26): the stage is mandatory (`RpmSystem::new` and the rpm object take no file but from a stage they are given), and a checked pair (bytes and signature) is dropped when the run ends: the run holds every `Ready`, and a dropped `Ready` withdraws the pair and takes it off the shelf (also after a refusal before the system is asked, and once the command answered). New tests in `tests/door/shelf_empty.rs` (while the system reads the file it waits; afterwards nothing waits; a refused run leaves nothing; a set leaves nothing); the removal is documented at `Desk::switch` and `RpmSystem::new`. No behaviour changed. AI help: Written with AI help, Claude Sonnet 5.5.
- Checked (card INST-8, this module's part): an rpm file can only be chosen where the rpm object takes part: `fitting` keeps it only on a Linux machine of the rpm family (os-release id or id-like), and the targets of a machine come only from the objects that fit, so an offer with a `+rpm` file has no candidate on another system. Test `tests/rpm_only_on_rpm_systems.rs`. Documenting the `format` field in the catalog docs belongs to the catalog module and the Catalog repository. AI help: Written with AI help, Claude Sonnet 5.5.
- Checked (card N5, package.find): obsolete here. This module has no `StoreRules`, no `package.find` and no PackageKit; "install on exactly the source that was found" is how an install already works: the order names the offer by source and name, the files are read again from that same source before anything is staged (`catalog-changed` otherwise), and the shown-set revision (`set-changed`) must still match. Only the card line is ticked. AI help: Written with AI help, Claude Sonnet 5.5.
- Checked: a refused or closed authorisation already has its own sentences (`packages.why.authorisation-denied`: nothing was done; `-dismissed`: nothing was installed), mapped in `why.rs` and tested in `why_tests.rs`; only the open card line is ticked. AI help: Written with AI help, Claude Sonnet 5.5.
- Added: `package.uninstall` asks first: the command names the question `packages.ask.uninstall` (en, de; same key `question` as the group module). Test: every command with access `delete` names a question that is a word in both languages. `source.remove` is a command of the catalog module, not of this one. AI help: Written with AI help, Claude Sonnet 5.5.
- Added: every state word of a Package row (`installed`, `changed`, `absent`, `not-ours`, `not-confirmed`) is a text object (en, de) `enum-package-state-<state>` (a title-case word) with a one-line meaning `enum-package-state-<state>-meaning`; the field `state` of the type Package is now a choice with these five words (`PACKAGE_STATES`), as the sibling modules declare their state words. The value of the row is unchanged. Not done: showing the word instead of the raw value in the grid needs the host/forms side (card enum state words as text). AI help: Written with AI help, Claude Sonnet 5.5.
- Fixed (text only): the 0.5.0 note named the git revision of fs-os-rpm; the module takes fs-os-rpm 0.3.0 from the registry. Added the plain test tests/words_complete.rs (en and de words complete; replaces the packer-based check). AI help: Claude Sonnet 5.5.

## 0.5.0

- Changed (breaking, pre-V1 working version, only lightly tested, may change): moved to the 0.8 contract family; OS object fs-os-rpm 0.3.0 from the registry (answers package.origin), fs-lib-package-command 0.4.0 from the registry. AI-assisted by Claude Sonnet 5.5.
- Added: every package row of a record of this module carries `source`, the source its record names.
- Changed (behaviour): the rows of packages installed outside this module (`not-ours`) have NO `source` field (it holds only a proven origin, and none is proven yet); the source of the catalog's offer is the new field `offered-by` (it was `source` before), shown and never meant for filtering.
- Changed (log only): the four silent fallbacks of the outside list (no OS object, catalog names nothing, too many names, the question did not finish) log at `warn`, not `info`/nothing, so a page with only this module's records says why in the log (card of 23.12.).
- Added (behaviour): a package of the catalog that is installed outside the installer (`not-ours`) can be updated here, and is then adopted as a record, ONLY when the system proves its origin: `package.origin` (fs-os-rpm 482505d4, fs-lib-package-command 0.4.0) names the signer key of our channel (the OS object's `channel_signer`; for rpm the pinned 16A4A3EE...4342). Everything else stays greyed with `packages.why.other-source` and Update is refused `other-source` (`not-installed` only when the system has nothing under the name): origin unknown, another signer, no signature, a repository alone (a repository name is a claim a person can edit and never counts), the same name from another repository. The row says in a new text field `note` (EN + DE, `packages.why.adopts`): installed outside the installer, managed by it after this update. The update is the ordinary signed fetch, verify and install; right before the switch, over the whole set (exactly one entry is the asked package), the key that verified the new file must EQUAL the channel key in full and the system must still name it (else `other-source`, nothing changed; a file of another trusted source never adopts); the record (`signer` = the new file's signer) is written only after the verified install, a failed one leaves none. The one-package page of a not-ours package offers the same. `OsObject::channel_signer` (default `None`: nothing is proven). AI help: Claude Sonnet 5.5.
- New crates.io crate in the lock: `caseless` 0.2.2 (reaches the module through fs-kernel-types; named for the advisors' review of the lock head). The lock also moves `windows-sys` 0.52 to 0.61.2 (fs-os-rpm 0.3.0).
- Not declared in `catalog/forms.json` yet: `source`, `offered-by` and `note` (card).
- AI help: Written with AI help, Claude Sonnet 5.5.

## 0.4.3

Working version, only lightly tested, may change. The Installed page shows the programs that are installed outside the installer (Changed (behaviour)).

- Changed: the menu texts of the commands say what they act on ("Update selected package" / "Remove selected package"; German "Ausgewähltes Programm ..."), and each has a short sentence for why it is greyed (`packages.cmd.package-update.grey`, `packages.cmd.package-uninstall.grey`).
- Added: the Installed page also lists packages of the catalog that are installed outside this module (read-only system query). Each such row says `not-ours`, the version the system names and the source of the offer; the module's own records stay first, the window and `total` count both parts. The catalog not read or not reachable: the page shows the module's own records only. `PackagesCore::with_names` takes the names of the offers (`offer_names_of(links)`); without it nothing outside is listed. Update and Remove on such a row are offered as for any present package; what they do for a package without a record is unchanged (see the report). AI help: written with Claude (Sonnet 5.5).
- Changed: a row of a package installed outside this module offers Open only (the command now also works for a package of the catalog the system has, without a record); Remove is never offered there; Update is greyed with the sentence `packages.why.other-source` (the origin of the installed file cannot be read yet: unknown counts as another source). The outside part asks the system about at most 200 offered names in one blocking step, more is refused (list shows own records only).

## 0.4.2

Working version, only lightly tested, may change. A fix: Update works again.

- Fixed: the service now draws `rows@1.1.0`, the version `catalog/forms.json` declares for the package and job lists. Before, it drew only `rows@1.0.0`, so the window asked for 1.1, got `unknown-form` (404), showed no rows, and Edit > Update (which needs a selected row) stayed greyed. No behaviour changes beyond that.
- Test: the forms `catalog/forms.json` declares are exactly the forms the service registers (red when one version differs).
- AI help: written with Claude (Sonnet 5.5).

## 0.4.1

Working version, only lightly tested, may change. Additive: a new command.

- Added (additive, working version, only lightly tested, may change): the command `package.open` (a person only): for a package this module installed, the OS object finds the program the package itself ships (fs-os-rpm: `/usr/bin/<package>` among the package's files, a regular root-owned file nobody else can write) and the module answers `launch <absolute path>`, or `not-installed` / `no-launchable`. The module only decides; the HOST starts the program as the person in the person's session (card at fs-starter-host; until it exists the answer does nothing visible). Offered on every installed package. AI help: written with Claude (Sonnet 5.5).

## 0.4.0

Working version, only lightly tested, may change. The minor number goes up because behaviour changes (an install refuses `key-missing`; update and removal go on when nothing runs).

- Changed (behaviour, working version, only lightly tested, may change): update and removal are no longer refused as "this system cannot be asked": the rpm object now answers `package.running` (fs-os-rpm fb1ab91d, fs-lib-package-command ca3ffe07: the files of the package against the processes; no only when every process was looked into). Update and removal go on only on a clear no; a program that runs, and an answer that cannot be given, still refuse (`running`, `running-unknown`).
- Changed (behaviour, security): an install run starts only while the rpm db already trusts the signing key of our channel (fingerprint 16A4A3EE563AEF51FCF0C55DED7B57C4A1904342, pinned in the module); otherwise it ends as `key-missing` and nothing runs as root. A run never imports a key, and `dnf install -y` now passes an empty key list, forced package checks (`*.gpgcheck=1`, `localpkg_gpgcheck=1`): measured, `-y` imports any key a repository names otherwise. The import itself is one visible, person-confirmed step of the installer's first start (not built yet; until then a machine whose rpm db lacks our key refuses installs).
- Every refusal, failure and cancel of an install, update or removal has a plain sentence of its own in English and German (`packages.why.<code>`): the gates (`coming-soon`, `needs-store`, `no-file-for-this-machine`, `not-supported`, `unsigned`, `file-mismatch`, `not-newer`, ...), the download and the signature check, a cancelled job, and the password question (closed: `authorisation-dismissed`, refused: `authorisation-denied`, read from the exit code of the root helper).
- Added (additive): the job row has a new value `why` with the sentence in every language (`text_map`) beside `reason`, which stays the code line; the form `rows` is 1.1.0 and shows `why` instead of `reason`. A failed gate now also carries the first value of its reason (`refused <gate> <code> <value>`).
- Test: every code written in the sources has a sentence of its own in both languages (a missing text fails).
- AI help: written with Claude (Sonnet 5.5).

## 0.3.0

- Closing the window does not stop a running install.
- Installing several packages works when the window closes its connection after the command: the job holds its own connection (before: `no-connection`, nothing installed). Cancelling the job still stops it before the switch.
- Working version, only lightly tested, may change.
- The module reads the module catalog over its own read link when it runs as its own process (V1: it still reads on the person's seat).
- Removal is still refused.
- After a cancel or a denied authorisation nothing is installed, but the window says nothing.
- After a successful install the page still shows Install until the row is selected again.
- The system's real password question was not tried yet (a test rule allowed the install).
- Remove is offered, but every removal is refused.
- Updating a program that has requirements is refused in the window (`update-with-requirements`); update with dnf for now.

- A `noarch` package (`any+any+rpm`) is offered for install; before, its button stayed disabled.

### English

- Port to the released line (pins and calls, no new function): fs-rpc and the module kit 0.9.1, contracts 0.7.8, fs-signing-openpgp 0.2.0 from the registry, fs-os-rpm eed5ccd4 (branch `unreviewed/sealed-on-main`), fs-lib-package-command dff944d6 (DEV-ONLY git rev), rust-version 1.95, workflow pins on fs-tool-release d2a5b2da (release signing names the purpose `package`); `catalog/types.bin` written again. fs-person-service (0.7.2) still brings the 0.7 kit beside 0.9 for the one question for the owner.
- Changed (behaviour), from the new contracts: a file whose signature does not name the purpose `package` is refused (`signature-purpose`, said in English and German: signed before purposes existed, a newer release is needed), also every signature made before purposes existed; a revoked or expired key that cannot be named by its full fingerprint reads as `check-failed`, and `signature-unknown-key` names only the fingerprint; a refusal with status 500 carries no detail any more.
- Installing a program that needs other packages: everything the catalog's `requires` names (components only, from the same source, at most 8 packages) is checked like a single install and handed to `dnf` in ONE run with one password question. All files pass signature and hash before the system reads any of them; if one thing is not as it must be, nothing changes. The page of the package and the job name what comes along. A connection that ends before the run changes nothing.
- Changed (behaviour): while the module installs, our own package channel is switched off for that `dnf` run and no weak dependencies are taken. What a file requires of ours must be installed or be part of the run, in the asked version (`needs <name>`, `needs-newer <name>`, `needs-rich`, `requires-unknown`); `freesynergy-form-source` and every other capability counts with what installed packages and the files of the run provide.
- Changed (behaviour): a component that an installed program requires is not removed (`needed-by <program>`).
- A limit: updating a package whose catalog entry has requirements is refused (`update-with-requirements`). This also means an installed 0.2.0 refuses to update `fs-module-packages` itself once its catalog entry has requirements, so that one update goes through `dnf`.
- A limit: the catalog has to fill `Offer::requires` (fs-catalog-appstream after 0.2.0, taken by the module catalog). An offer that only carries the old property is refused (`requires-not-resolved`).
- Changed (behaviour): `package.install` declares `expect: required`. The row of an absent package carries a `revision` that stands for everything that would be installed (name, release, source); the sender gives it back as `Invocation.expect`. Missing or different, also for an install of one package: refused with `set-changed`, nothing is installed. A host that does not send the expectation can install nothing.
- Changed (behaviour): when what comes along cannot be worked out, the page of an absent package offers no install and carries `reason`, one sentence in English and German (before: no `with` and install offered).
- Fixed: the module that runs as its own process now reads the catalog that runs as its own process, over the read link of fs-rpc 0.9.2 (it offers `page` and `tree` of `SoftwareOffer` only, never starts the catalog; until a later step it reads on the person's seat). Before, every offer was "unreachable" and nothing could be installed.
- Changed (behaviour): the page of an absent package names apart why it cannot say what comes along: the catalog is not running or does not answer (`catalog-offer-unreachable`), has not been read yet (`catalog-not-read`), offers no such package (`catalog-offer-unknown`), or its entry cannot be read (`catalog-offer-broken`). The sentence `catalog` is gone. For a required component the same words are said instead of `required-not-found` when the catalog is away or unread.
- AI help: written with Claude (Sonnet 5.5).

## 0.2.0

### English

- Working version, only lightly tested, may change. Limits: an offer that needs other packages is refused; update and removal are refused until `package.running` is served; installing from the window was never tried end to end.
- Changed (behaviour): the one-package page of a name this module has no record of answers a row, never an empty page: state `absent` (install offered, nothing else), `not-ours` (the system has it, nothing offered) or `not-confirmed`. Update and uninstall of such a package are refused with `not-installed` (409; before: `unknown-record` 404 `not-installed-by-this-module`).
- Changed (behaviour): before the root dialog, a file that requires a `fs-*` or `freesynergy-*` capability the system lacks is refused with `needs <name>`, every missing one named; if this cannot be asked or read, it is refused with `requires-unknown`. The question is asked on the checked bytes, as the person (signature and hash first). Pin: fs-os-rpm 9a772cd2.
- A step back: a program that needs a FreeSynergy module which is not installed (example: fs-tasks needs fs-module-planning) is now refused with `needs <name>`, while 0.1.2 could still get the module through dnf. This stays so for such programs until installing with requirements is built.
- Who must move: a caller that expects an empty page or `unknown-record` for a package without a record.
- AI help: Written with AI help (Claude Sonnet 5.5).

## 0.1.2

### English

- The package service stays up while it waits for its owner ("me"). It starts with `serve_late` (fs-kernel-service-shell 0.6.7) and the owner source of the module person (`installation_source`, fs-person-service 0.6.6) instead of ending after 30 s. Before "me" exists it refuses every write with `not-set-up-yet` (503) and answers empty pages with the notice `not-set-up-yet`; when "me" comes, new connections get the module's own door, no restart. Behaviour after "me" is as before. Pins: fs-rpc and fs-kernel-service-shell 0.6.7, fs-interfaces 0.6.17, fs-person-service 0.6.6; the dev-dependency on the module catalog moves to its head ba81bbe0 (0.2.3) so the graph has one fs-person-service. New test `waits_for_owner` runs the shell's rows NS1-NS11 (`late_rows`) against the real start.
- Who must move: nobody.
- AI help: Written with AI help (Claude Sonnet 5.5).

## 0.1.1

### English

- Takes fs-rpc 0.6.6 (registry `freesynergy`; lock moves fs-interfaces, fs-kernel-registry, fs-kernel-formats, fs-kernel-decision to 0.6.16, fs-kernel-rights and fs-trusted-path to 0.6.6). Under 0.6.6 a module gets a read link to a neighbour only if the PUBLISHER lists it as a reader; the module catalog 0.2.2 lists `packages`. The package now requires `fs-module-catalog >= 0.2.2`.
- The end-to-end test `catalog_link` runs against the catalog head b01b5def (0.2.2), through the reader rules of fs-rpc 0.6.6 (`reader_for` with the maker's key, needs and reads): the offer is read and installed.
- The CI caller is pinned to fs-tool-release 75d96558.
- Who must move: fs-module-catalog must be 0.2.2 or newer (it names `packages` as its reader); a catalog older than 0.2.2 under fs-rpc 0.6.6 is read by nobody, and the packages module then sees no offer (refusal "catalog-not-read"/"unreachable").
- AI help: written with Claude (Sonnet 5.5); the change was reviewed by AI (Opus advisor reviews) and tested by CI.

## 0.1.0

### English

- Pins on one contract state (v0.6.10, from the registry): fs-interfaces, fs-kernel-registry, fs-signing, fs-catalogs and fs-formats 0.6.10; fs-person-service 0.5, fs-os-rpm 3cb61bab, fs-signing-openpgp b485fb2d, fs-package-command 901055c8, fs-catalog-appstream 7bd711ef; tests against fs-module-catalog caaa7031 (0.2.0). The CI caller is pinned to fs-tool-release 87cf0b01 (doors entry for desk.rs, Windows unzip stand-in).
- The module brings its words (`texts/de.mf2`, `en.mf2`, packed into `data/texts/`): column heads, field labels and command names are no raw ids any more.
- The page of one package shows version, state and package system (`single-record` maps `item`, `fields`).
- For a window (CO-6): an installed package and a running job say which commands are offered on them (`may`; a hint, the door still enforces); form `rows` for the type `PackageJob`.
- A step opens its job once: a repeat is answered with that job (`repeated`) and runs nothing, another request under the same step is refused (422). Before, every step was refused.
- Contract: fs-kernel-interfaces 14ae29a3 (0.6.0). Pin only, no code change.
- First part of the module: the trait `Gate`, five gate objects and `Gates::judge`, which hands out `Admitted` only when every gate passed.
- All reasons are listed, not only the first. A gate that cannot check counts as a "no" and is marked so.
- An unsigned entry or one without a file for this machine is refused with its reason instead of being dropped.
- `Gates` is built only with the five standard gates (`Gates::standard`, `Gates::add`); `Admitted` cannot be copied and borrows its offer; the kinds are data (`Kinds`) instead of an empty trait.
- The install flow up to the stage: traits `Fetch` and `Watch`, `Downloader`, `Downloaded::check`, `Checked::confirm` (judges the current catalog again), `Shelf` (bounded, a dropped guard withdraws). No command to the system yet.
- New crate `fs-package-service`: forms for installed packages and jobs, `package.install/update/uninstall` and `job.cancel` (person only), the `https` fetch, the rpm object. Installing refuses until the module catalog serves the files of an entry; update and removal refuse until the rpm object answers `package.running`.
- Offers: the contract `Offers` (read link to the module catalog) replaces the own port; the offer is read again before the commit; gates `cell-matches-offer` and `no-downgrade`; provenance in the job record; `package.state` and the contract `Presence` replace the own ones.
- Written with the help of Claude (Anthropic).

### Deutsch

- Pins auf einen Vertragsstand (c4c42e60, v0.6.1): module kit und Tür 0.6.1, fs-person-service 0.5, fs-os-rpm c54cc4bb, fs-signing-openpgp 6c471383; Tests gegen fs-module-catalog a4de10e3 (0.2.0).
- Für ein Fenster (CO-6): ein installiertes package und ein laufender Auftrag sagen, welche Befehle sie anbieten (`may`; nur ein Hinweis, die Tür prüft weiter); Form `rows` für den Typ `PackageJob`.
- Ein step öffnet seinen Auftrag einmal: eine Wiederholung bekommt diesen Auftrag genannt (`repeated`) und führt nichts aus, eine andere Anfrage unter demselben step wird abgelehnt (422). Vorher wurde jeder step abgelehnt.
- Angebote: der Vertrag `Offers` (Lese-Verbindung zum Modul catalog) ersetzt den eigenen Port; das Angebot wird vor dem Commit erneut gelesen; Pruefungen `cell-matches-offer` und `no-downgrade`; Herkunft im Auftragsdatensatz; `package.state` und die `Presence` des Vertrags ersetzen die eigenen.
- Vertrag: fs-kernel-interfaces 14ae29a3 (0.6.0). Nur der Pin, kein Code geaendert.
- Erster Teil des module: der Trait `Gate`, fünf Gate-Objekte und `Gates::judge`, das `Admitted` nur ausgibt, wenn jedes Gate zugestimmt hat.
- Alle Gründe werden genannt, nicht nur der erste. Ein Gate, das nicht prüfen kann, zählt als Nein und ist so gekennzeichnet.
- Ein unsignierter Eintrag oder einer ohne Datei für diesen Rechner wird mit Grund abgelehnt statt weggelassen.
- `Gates` entsteht nur mit den fünf Standard-Gates (`Gates::standard`, `Gates::add`); `Admitted` ist nicht kopierbar und leiht sein Angebot; die kinds sind Daten (`Kinds`) statt eines leeren Traits.
- Der Installationsablauf bis zur Bühne: Traits `Fetch` und `Watch`, `Downloader`, `Downloaded::check`, `Checked::confirm` (beurteilt den aktuellen Katalog noch einmal), `Shelf` (begrenzt, ein fallengelassener Wächter zieht zurück). Noch kein Befehl ans System.
- Neues crate `fs-package-service`: Formulare fuer installierte Pakete und Auftraege, `package.install/update/uninstall` und `job.cancel` (nur Person), der `https`-Abruf, das rpm-Objekt. Installieren lehnt ab, bis das module catalog die Dateien eines Eintrags liefert; Aktualisieren und Entfernen lehnen ab, bis das rpm-Objekt `package.running` beantwortet.
- Mit Hilfe von Claude (Anthropic) geschrieben.
