# Windows checks: open-page search and selection translation

Use the exact matching unpacked Preview in an interactive disposable Windows desktop with WebView2 installed. Do not reuse the installed browser profile, real history, private tabs, accounts, or clipboard data. Both tests create their own temporary fixture. The origin is IPv4 loopback; a separate, non-forwarding local proxy accepts connection attempts, closes the socket, and never reaches a translator. Use an isolated Windows guest as a second network boundary.

    pwsh -NoProfile -File .\scripts\page-find-smoke.ps1 -PreviewExe 'C:\test\NOIVARD-Preview.exe'
    pwsh -NoProfile -File .\scripts\selection-translate-smoke.ps1 -PreviewExe 'C:\test\NOIVARD-Preview.exe'

Replace the path with the exact candidate. Keep the desktop unlocked and idle during input checks.

The release workflow uses `-InstalledDisposableRunner -ExpectedExeSha256 <packaged exe SHA-256>` instead. That mode requires an idle, interactive GitHub-hosted Windows runner and the actual installed location. It preserves the runner's migration profile, verifies the exact installed executable, temporarily substitutes a marked synthetic profile, and restores the previous one after each test. It refuses this mode on a developer desktop.

## Open-page search

The test explicitly opens two documents, leaves a third restored but unloaded, and leaves a fourth blank. It asks the native search to match rendered text in another already-loaded page, skip hidden, input, textarea and editable content, reject a result whose text changes in the same live document, and finally scroll the valid result into view. No additional document loads or destination-connection attempts are allowed. It also checks that search text does not appear in the regular profile or session journals and that the search cannot open on a private document.

For a visual spot check, add a second ordinary window and put a unique phrase in an already-loaded document there. It must not appear when the other window searches. On slow hardware, a partial result or a clear failure is preferable to waking an unloaded page; never infer coverage of all tabs from a small test fixture.

## Selection translation

The test clicks a synthetic ordinary selected span next to a different visible sentence and checks that consent contains only the selected phrase and the current provider. It checks that **Cancel / No** is the default and leaves the clipboard sequence number, browser children and network counter untouched. Changing provider to DeepL in Settings does not navigate. The positive **Open without copying** check is restricted to the verified installed executable on an interactive GitHub-hosted Windows runner. It waits for a reserved HTTPS canary to hit the non-forwarding proxy from the same private WebView2 runtime, verifies that runtime's active program-scoped outbound block, and then requires the exact plain landing URL (no selection, query or fragment) and the expected CONNECT request at the local proxy. The block is removed after the synthetic children and runtime have exited. If isolation cannot be proved, the script fails before clicking rather than contacting DeepL. Clipboard contents are never read or written by the script.

The test sees the application context menu in regular editable and private contexts and leaves it without executing unrelated actions. Check visually that there is no **Перевести выделенное…** row on an empty selection, an editable field or iframe, or a private-window selection; the custom painted menu does not expose its rows to this test. In a disposable user with a clipboard containing only arbitrary fixture text and the same closed proxy, optionally test **Скопировать и открыть** by pasting into a local empty editor instead of the provider; only the exact previewed phrase should paste. Do not use a real clipboard or submit text to an external provider.

Linux fixture-only commands:

    pwsh -NoProfile -File ./scripts/page-find-smoke.ps1 -FixtureOnly
    pwsh -NoProfile -File ./scripts/selection-translate-smoke.ps1 -FixtureOnly

They compile the Win32 observers and test the local HTTP fixtures and non-forwarding proxy. They do not execute Win32, WebView2 UI, or a provider. A pass is not Windows clearance.
