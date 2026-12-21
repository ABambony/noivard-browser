# Guide overlay: Windows checks

Use the matching unpacked **Guide Preview** on a disposable, interactive Windows desktop with an up-to-date WebView2 Runtime. Leave the production browser and its profile alone. Use a public HTTPS reference page you explicitly authorize opening, without sign-in, tokens, or credentials. A page you control with one ordinary interactive control and plenty of scrollable content is useful. Do not run a game: an empty Windows app is enough to check foreground behavior.

The standalone smoke refuses to choose a site for you:

    pwsh -NoProfile -File .\scripts\guide-overlay-smoke.ps1 -PreviewExe 'C:\test\NOIVARD-Preview.exe' -GuideUrl 'https://your-approved-host.example.org/guide'

Replace both placeholders, rather than opening the example hostname. The command calls the same isolated viewer process using the production length-framed anonymous input pipe. It tests a normal topmost frame, a Win32 move/resize, the actual Ctrl+Shift+F9 registration against an empty temporary form, a supplied WebView2 profile override that must be refused, and removal of the dedicated temporary view when its source-process pipe closes, even while hidden. It never starts a game, sets a global hook or injects code into another process. It compares only temporary profile canaries. No Steam, system-profile, DPI setting or registry changes are required. It does **not** verify that WebView2 rendered an arbitrary operator-selected page's content.

Test the parent route separately; a direct-pipe smoke cannot cover parent process environment or normal tab selection:

1. Start the exact Preview in your disposable account, keeping the factory disk-cache setting in place. In a regular tab, open the approved reference, wait for the page to load, right-click that active tab and choose **Гайд поверх игры…**. Confirm it opens the expected page and the regular tab remains. Its Windows caption should show the site and **Ctrl+Shift+F9**. If the caption says the hotkey is unavailable, use a clean test session for the hotkey check rather than overriding another app's registration.
2. Without typing into the guide, focus an empty app. Confirm the guide floats above it; press Ctrl+Shift+F9 twice. It should hide and show without stealing foreground or keyboard focus. Drag the guide by its title bar, resize by its frame, and check scrolling/clicking one ordinary page control. If possible check at 100% and 150% DPI. Exclusive-fullscreen game behavior, game frame rate, overlays inside games, and anti-cheat compatibility are not tested.
3. Close the guide with its own X and confirm the originating browser remains open. Reopen the guide, hide it, then close the originating browser window. The guide process should also exit and normally remove the temporary directory after WebView2 releases it. If cleanup fails, note the use of file locking or a browser crash rather than claiming isolation was disproved.
4. Try the menu in a private window with the same explicitly approved page, from the new-tab surface, from a browser-owned settings page, and on an ineligible local/internal URL. It must not launch the isolated viewer. A viewer accepting a genuinely authenticated/source-browser session fails the check. Same-origin links and page controls may work, but top-level cross-origin links, popups, downloads and permission prompts must not escape into ordinary use. Do not sign in or use a real credential page to test this.
5. On a disposable user with an intentional WebView2 profile override, the viewer must display **Гайд недоступен** with the protective explanation, without opening a web page or creating a temporary WebView2 profile. Do not change or disable existing managed policies on a real user. The hostname check is syntactic; it is not a DNS/network sandbox.

### Another ordinary window

On the factory cache setting, use **New window**. In that window, open the approved reference page and open the guide from its active tab. The guide should display the site's domain without a WebView2 override warning. In a separate disposable session, deliberately inherited external WebView2 overrides must be refused in both ordinary windows, even if the overridden cache argument has the same text as a default. No changes to registry policies or existing WebView profiles are needed.

Linux-only fixture command:

    pwsh -NoProfile -File ./scripts/guide-overlay-smoke.ps1 -FixtureOnly

It compiles the Win32 observer and exercises synthetic rectangle checks only. It does not start the product, register a key, navigate, or count as a Windows pass.

## Installed candidate: native refusal only

The hosted Windows release workflow passes `-NativeRefusalsOnly -ExpectedExeSha256 <packaged exe SHA-256>` to the exact installed executable. It sends local and file addresses plus one reserved `.example` guard input. It checks the native isolation warning, no synthetic-profile writes, no connection to a non-forwarding loopback endpoint, and termination on owner-pipe EOF. This is not a positive WebView2, topmost, or global hotkey test; run the positive procedure above separately. No hosts, proxy, registry, or firewall settings of the test machine are changed.
