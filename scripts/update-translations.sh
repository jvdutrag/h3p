#!/usr/bin/env bash
# Updates lang/h3p.pot with the @tr() strings from ui/ and merges them into the .po catalogs.
# Requires: cargo install --locked slint-tr-extractor  ·  gettext (msgmerge, msgfmt).
# Afterwards, translate the new or "fuzzy" entries in lang/<idioma>/LC_MESSAGES/h3p.po.
set -euo pipefail
cd "$(dirname "$0")/.."
find ui -name '*.slint' | sort | xargs slint-tr-extractor --no-default-translation-context \
  --package-name h3p -o lang/h3p.pot
for po in lang/*/LC_MESSAGES/h3p.po; do
  msgmerge --quiet --update --backup=none --no-fuzzy-matching "$po" lang/h3p.pot
  msgattrib --no-obsolete -o "$po" "$po"
  msgfmt -c --statistics -o /dev/null "$po"
done
