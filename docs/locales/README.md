# Website translations

The catalogs cover the homepage, walkthrough, image descriptions, accessibility
labels, setup guide, privacy policy and page metadata. Product names, commands,
extension IDs and example keyboard keys remain unchanged.

The default is **Follow browser**: supported entries in `navigator.languages`
are tried in order; unsupported languages fall back to English. Explicit manual
selection is saved separately. A `languagechange` event updates automatic mode.
Chinese script preferences are preserved, and Arabic uses RTL page direction.

English and Simplified Chinese product copy are authored locally. The additional
catalogs were initially machine translated, with checks for key coverage, markup,
product names and selected terminology. They have not all been reviewed by native
speakers; corrections are welcome. Keep existing catalog keys stable when editing.

Run `node --test scripts/test-website-language.mjs` to check matching and coverage.
The language matching helper and registry are reused from the MIT-licensed
Screen Buoy project by the same author.
