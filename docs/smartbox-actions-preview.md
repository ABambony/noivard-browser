# SmartBox actions in NOIVARD Preview

* **… → Добавить на Табло** pins the current loaded site as a start-page
  shortcut without changing the page. It uses the existing 18-tile board and
  makes the board visible if it was hidden, as manual shortcut creation does.
  Existing tiles are never replaced by Add. Equivalent normalized links are
  not duplicated. The action is unavailable in private windows, on unloaded
  or internal pages, and for a full board or an invalid/overlong address.
* In **Настройки → Оформление → Панель браузера**, **Открывать главную
  страницу сайта по нажатию на домен** is off by default. When enabled,
  the highlighted idle domain of a loaded ordinary page is a link to that
  origin's root. It keeps HTTP versus HTTPS, the actual host and port,
  and discards only the path/query/fragment from the navigation destination.
  The page title, the rest of the address field and Ctrl+L still enter the
  full editable URL. If the authority and title don't fit, the fallback stays
  the normal full edit. The domain link isn't active during edit/focus/IME
  or on the root page itself.

The two actions recheck the actual selected WebView2 document. The Tableau
write re-reads the board under the profile lock. No separate history or
profile files were added. Existing group and session formats are unchanged.

References: [SmartBox](https://browser.yandex.com/help/en/search-and-browse/smart-string),
[Tableau](https://browser.yandex.ru/help/ru/personalization/tableau).
The interface and code are NOIVARD's. Rendered examples are from the actual
shared source renderer, not a Windows/WebView2 runtime capture.
