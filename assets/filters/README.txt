Bundled filter data: EasyList and EasyPrivacy
Copyright: The EasyList authors (https://easylist.to/).
Source: https://easylist.to/easylist/easylist.txt
        https://easylist.to/easylist/easyprivacy.txt
Snapshot 202612211359, 2026-12-21, source commit:
https://github.com/easylist/easylist/tree/88ee165c842811e99f0e257f0e0c2e5aa3dc17c8

The two text files are provided unmodified. Their upstream licenses and
attribution remain in each header. See https://easylist.to/pages/licence.html
and the included CC-BY-SA-3.0 and GPL-3.0 texts. These are separate data
files, not a change to the browser application's license.

NOIVARD compiles offline request rules from the two lists and a conservative
CSS-only subset from EasyList. The generated filter tables are offered under
CC BY-SA 3.0; the conditions and upstream attribution apply to these tables
too. Request compilation excludes cosmetic rules, scriptlets, response
rewrites and unsupported conditional blocks. A separate cosmetic table
compiles plain vetted ad-container selectors and their exceptions only.
Explicit popup rules are mapped to an independent popup table; source and
party restrictions are preserved. See src/filter_build.rs for the exact
transformation and src/cosmetic_filter.rs for the CSS subset. No list script
or external resource is executed or fetched.
Brave's unmodified MPL-2.0 adblock crate:
https://crates.io/api/v1/crates/adblock/0.13.11/download

The compiled bundled snapshot works offline from first launch. The normal
window's protection panel also supports manual refresh of the two fixed
official feeds listed above. Their original source and attribution remain
in the versioned local cache. The CC BY-SA terms above also apply to tables
compiled in memory using the same restricted transformation. No list
service is contacted on startup or on a page visit; private windows never
initiate updates. Editing the bundled sources does not alter active rules.
Failed or incomplete updates do not replace a working pair. The original
bundled snapshot, AdAway hosts and local rules remain available offline.
