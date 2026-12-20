"""Collect attribution for exactly the Cargo packages in the locked target graph."""
import json
import pathlib
import subprocess

meta = json.loads(subprocess.check_output([
    'cargo','metadata','--format-version','1','--locked','--offline',
    '--filter-platform','x86_64-pc-windows-gnu'
]))
print("NOIVARD Browser — third party notices")
print("AdAway default blocklist. Unmodified source included in AdAway.txt.")
print("Kicelo, Dominik Schuermann and the AdAway contributors.")
print("https://github.com/AdAway/adaway.github.io/commits/master")
print("CC BY 3.0 https://creativecommons.org/licenses/by/3.0/")
print("The browser reads domain names and also matches subdomains.")
print("WebView2Loader.dll — see LICENSE.txt and NOTICE.txt.")
for package in meta["packages"]:
    if not package["source"]:
        continue
    folder = pathlib.Path(package["manifest_path"]).parent
    print("\n",package["name"],package["version"],package["license"])
    print((folder/"LICENSE-MIT").read_text(encoding="utf-8"))
    if (folder/"LICENSE-UNICODE").exists():
        print((folder/"LICENSE-UNICODE").read_text(encoding="utf-8"))
