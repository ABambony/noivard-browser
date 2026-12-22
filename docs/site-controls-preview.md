# Site data and permissions in NOIVARD Preview

On a loaded ordinary HTTP or HTTPS page, open the shield, then use the direct data row or **Разрешения**. These controls are not offered in private windows,
on internal pages or for an unverified/failed document.

**Очистить данные сайта (без cookies)** asks for confirmation of the actual
scheme, host and port. It clears only that origin's supported first-party
localStorage, IndexedDB and site Cache Storage. Other tabs in the same
profile can see the change if they use that exact origin. This is not a
clear-all command: cookies (including shared-domain cookies), other origins,
sessionStorage, the browser HTTP cache, history, passwords and third-party
partitions are not cleared. The browser does not reload the page or try a
wider command if the installed Edge/WebView2 cannot perform the operation.

Choose **Разрешения** to see the saved rules for **Камера**, **Микрофон**,
**Геолокация** and **Уведомления**. Choose one kind to block it for this
origin or reset its saved rule to the WebView2 default. This does not grant
access, override global/browser/Windows policy, or promise a prompt.
The official native settings collection is read on demand and only the
matching origin's saved values are displayed. If reading fails but changing
rules is available, the status is shown as unknown. Other origins' keys are matched transiently; their
permission kinds and values are not read or shown. Changed browser focus,
navigation, unsupported APIs or an ambiguous response suppress results.
The rule reset is anchored to the exact origin and kind. A user may need to
reload manually before the page observes a changed rule.

The flat shield shows the connection scheme, not certificate validation or
a guarantee of safety. Select **Блокировки на странице** for actual filter
details and pause/resume. Original filter rules, exceptions and copy actions
remain under **Дополнительно**. **Esc** or the X closes the popup; Back or
Left returns to an earlier panel, where present.

Implementation references:
- [Chromium Storage protocol](https://chromedevtools.github.io/devtools-protocol/tot/Storage/#method-clearDataForOrigin)
- [Microsoft WebView2 Profile4](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile4)
- COM signatures checked against official Microsoft SDK 1.0.2903.40.

On Windows, check with synthetic test origins, not a real sign-in profile:
use different localhost ports or test hosts, put different data/permissions
on each, confirm exactly one site, and verify the other remains untouched.
Test cancelling the confirmation, then navigating while it is open, and
opening the shield on an internal/private page. Native Windows/WebView2
execution was not done in the cloud. Rendered scenes use synthetic fixtures.
