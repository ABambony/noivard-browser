// No network calls, storage, other hosts or privileges. The page reports the value after load.
document.documentElement.dataset.noivardQaMarker = "present";
const marker = document.createElement("p");
marker.textContent = "NOIVARD QA: локальное расширение работает.";
document.body.appendChild(marker);
