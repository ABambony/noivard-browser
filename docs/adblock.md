# Built-in network shield

The shield is on by default. Its list snapshot ships with the release and
works offline from the first navigation. No browsing URL or history is sent
to any filter-list provider. The normal and private browser processes
maintain separate in-memory per-tab reports (host, request type and count;
no query, path or document text). Normal site exceptions and custom hosts
retain their existing storage policy. A site exception takes priority over
the network engine and the custom/AdAway host rules. The separate “Block
popups” and “Show images” switches are independent.

Brave adblock-rust runs EasyList and EasyPrivacy network rules (including URL,
resource type, top-level source domain, first/third party, list exceptions).
Explicit popup filters are compiled to a separate table and also apply to
click-initiated new-window requests, without prohibiting ordinary user-opened
links. The original AdAway snapshot and user host rules remain available, with
an exception from the network list winning over AdAway but not an explicit
user host block. The UI records hosts only after successfully canceling a
request; a blocked popup appears as a separate request type.

WebView2 1.0.2365+ supports the source-kinds request filter used for page,
iframe and dedicated-worker requests; older runtimes use the previous
document filter. Shared/service worker traffic is not attributed to a tab.
A top-level navigation is never rejected as a subresource. Frame documents
are checked when WebView2 makes the browser-generated frame destination
available; the frame's subresources are still checked independently.
Scriptlets, service-worker attribution, URL rewriting, removing tracking
parameters on the wire, and video streams with stitched-in ads are not
features of the shield. It is not an ad-free-site
guarantee. Explicit user navigation via the address bar is preserved.

## Cosmetic hiding

The same shield switch controls a conservative CSS-only subset of EasyList.
It can hide a known ad container even if its requests were already blocked.
Only listed domain-specific ad class/ID selectors and a short reviewed
generic selector set are compiled. No complex selectors, filter code, third-
party styles, arbitrary declarations or remote updates are executed. The
fixed stylesheet guards form, dialog and media controls, skips sensitive
hosts/routes, and observes site and list exceptions. It runs on the current
top-level origin only, after HTML meta CSP is available. If CSP disallows the
stylesheet or JavaScript was disabled in the browser, no cosmetic styling is
applied. Turning the shield off removes its sheet from an existing tab; a
reload can still be necessary to retry previously blocked network resources.
The same rules work in private browsing without a persistent cosmetic report.
Selector counts are not included in the site's network request counts.

## Site controls and list maintenance

Click the address-bar shield for the invoking tab's current top-level host.
The 10-minute pause affects only that tab and that exact hostname, including
its network and cosmetic filters. It ends on a different hostname, tab
removal or resume. It is never written to the profile, including on exit.
“Always allow” is a separate preference, held only in memory in private mode.
The popup and image *browser settings* remain independent of the shield.
New requests pick up changes immediately. Reload the site yourself to retry
already-blocked content; the browser does not implicitly resubmit a form.

“Обновить” in the normal window fetches both official HTTPS feeds as data
outside WebView2. No browsing URL, referrer or profile cookie is supplied.
List versions and the result are shown in the protection panel. An input that
cannot be fetched, validated, compiled or cached does not partially replace
the installed lists. Startup can activate a validated local pair offline;
the compiled bundled snapshot works without any cache. Private processes
may read that cache but do not initiate refreshes.

## Maintainers

Sources, exact revision, hashes and licenses: assets/filters/. To refresh,
retrieve the two official HTTPS feeds into a temporary folder; inspect their
headers, source commit, sizes, licenses, and exception changes; run the
regression tests and update README.txt plus SHA256SUMS.txt before replacing
the snapshots together in a private candidate. Do not blindly download on
every visit/build. The snapshots compile in build.rs with the same pinned
adblock crate version as the runtime. Package the unchanged sources,
attribution and license texts in filters/ in installers and portable builds.
