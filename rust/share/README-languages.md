`languages.json` is generated: it is a copy of `web/src/languages.json` (the interface languages
of the installer, produced by `web/share/update-languages.py`) and the Weblate merge workflow
(`.github/workflows/weblate-merge-po.yml`) regenerates both files. Do not edit it by hand.
`agama-cli` embeds it to offer the same languages in `agama tui`.
