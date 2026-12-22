# Ordinary windows in NOIVARD Preview
The separately downloaded Windows x64 Preview remembers open windows for its
own profile. No installed-browser settings or updater behavior change.

* **Menu → Выйти из всех окон** (also Ctrl+Shift+Q) requests a checkpoint from
  each open normal window and exits those windows only after every one is ready.
  On relaunch from the executable, the browser restores all saved ordinary
  windows. If a window is busy (for example, a download or modal dialog), the
  quit is cancelled. Private and detached copy windows are left alone.
* **Close window** (X or Ctrl+Shift+W) is different: with another normal
  window open it forgets just the closed window. The last ordinary window is
  saved. Closing its last tab is not a request to restore that tab. Ctrl+N
  always opens a new window without replaying saved ones.
* After an unexpected stop, relaunch when no ordinary window from this build
  is still open to restore every usable last checkpoint. A concurrently
  running normal window is not duplicated. If a child cannot start, its
  record is retained for a later cold start.
* This saves tab order, selected tab, pins, mute/zoom, groups and split
  layout. It does not save unsent forms, playback position, per-page running
  state or physical window positions. It does not move live tabs between
  windows. It does not add any new history; the normal profile still saves
  open tabs even when visited-page history is disabled.
* This Preview supports up to 32 saved windows and 4 MiB per window
  checkpoint. A damaged slot does not suppress other valid slots. If all
  slots are damaged or the registry is new, the older single-window journal
  remains the fallback; a deliberate empty state is not a damaged slot.

Implementation: profile.lock serializes per-window registration, snapshot
mutation, shutdown retirement and ticket consumption. Lifetime Windows
sharing locks distinguish active windows from saved records. A cold leader
hands each dormant record to a child using a bounded one-use ticket; this
does not delete the saved snapshot. Named Win32 events for All Quit are
separate from updater handoff. Installed (non-Preview) builds omit this path.
