# Forty restored tabs on Windows

Use an interactive, disposable Windows desktop with WebView2 Runtime present. Unpack the exact x64 Preview (including its loader DLL). Do not point the test at an installer or a running browser's real profile. Run from the matching source directory:

```powershell
.\scripts\restored-tabs-smoke.ps1 -PreviewExe 'C:\test\unpacked\NOIVARD-Preview.exe'
```

Substitute the actual executable filename. Keep the desktop unlocked and avoid interacting with it during the test. No administrator rights, remote site, GitHub token, or production profile are needed.

The fixture creates a fresh profile containing forty distinct loopback URLs. It tests one ordinary window and one with split view. In each case it launches the actual browser, waits for the expected document title and requests, closes it normally, then relaunches from the browser's own saved checkpoint. The HTTP origin serves a different uncacheable title per request. The counters must show exactly one visit per visible page on each launch; the other restored pages must stay untouched. After switching with Ctrl+8 only that additional page may fetch; Ctrl+3 must return to the already loaded page. The test also checks restored count, order, selection, pinned flag and split configuration on disk. It does not measure RAM, FPS, startup time, or unlimited idle intervals.

To check only the fixture on a machine without Windows/WebView2:

```powershell
pwsh -NoProfile -File ./scripts/restored-tabs-smoke.ps1 -FixtureOnly
```

This starts a loopback HTTP origin and checks that an unexpected duplicate request or a request for a background tab fails the count assertion. A passing fixture-only run **is not a Windows browser pass**.
