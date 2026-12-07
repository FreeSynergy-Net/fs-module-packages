# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.1.0

### English

- First part of the module: the trait `Gate`, five gate objects and `Gates::judge`, which hands out `Admitted` only when every gate passed.
- All reasons are listed, not only the first. A gate that cannot check counts as a "no" and is marked so.
- An unsigned entry or one without a file for this machine is refused with its reason instead of being dropped.
- Written with the help of Claude (Anthropic).

### Deutsch

- Erster Teil des module: der Trait `Gate`, fünf Gate-Objekte und `Gates::judge`, das `Admitted` nur ausgibt, wenn jedes Gate zugestimmt hat.
- Alle Gründe werden genannt, nicht nur der erste. Ein Gate, das nicht prüfen kann, zählt als Nein und ist so gekennzeichnet.
- Ein unsignierter Eintrag oder einer ohne Datei für diesen Rechner wird mit Grund abgelehnt statt weggelassen.
- Mit Hilfe von Claude (Anthropic) geschrieben.
