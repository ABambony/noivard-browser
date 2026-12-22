# Active groups and navigation history
This private Preview adds a group selector at the left of the tab strip after
a group is created (or open it through Alt+G / the main menu). Home shows tabs
without a group; the selector lists all groups and tab counts. Ctrl+Tab and
Ctrl+1…9 move inside the active view. The global tab finder (Ctrl+Shift+A) still
finds every tab and can switch views. A new tab inherits the active group,
and links opened from a tab inherit the source tab's group.

Switching does not close, move, or recreate live tabs. An already sleeping
tab still reloads on selection under the existing memory rules. Saved sets,
group create/rename/move/ungroup, pin and undo-close remain available.
The selected tab determines the active group after restart; v13's per-window
session format has not changed. An inactive split stays in memory and returns
when compatible. A split hidden by selection outside the pair is not saved
on shutdown, preserving the v13 recovery format. Private groups stay in RAM.

Right-click an available Back or Forward arrow on a loaded site to request its
WebView2 history. The menu shows up to 12 available HTTP(S) entries in that
direction, not visits from other tabs or a persistent browser log. WebView2's
native CDP methods Page.getNavigationHistory and Page.navigateToHistoryEntry
provide real entry identity, including repeated URLs. Before acting, NOIVARD
re-queries the same controller and checks the current ID, destination ID and
URL. Unsupported/error replies do not cause a fresh URL navigation or a
guessed traversal. Single left click still follows normal browser navigation.
Engine history is not reconstructed for crashed, sleeping/restored or closed
WebViews; no site script or new persistent history file is used.

The Windows cross-build verifies the SDK signatures, not live WebView2 support
or navigation on a Windows desktop. The screenshot fixture feeds synthetic
CDP response JSON into the exact same parser and menu renderer.
