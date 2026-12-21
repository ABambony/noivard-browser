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
print((pathlib.Path("assets/filters")/"README.txt").read_text(encoding="utf-8"))
for package in meta["packages"]:
    if not package["source"]:
        continue
    folder = pathlib.Path(package["manifest_path"]).parent
    print("\n",package["name"],package["version"],package["license"])
    print(f"Source: https://crates.io/api/v1/crates/{package['name']}/{package['version']}/download")
    files = [folder/x for x in ("LICENSE-MIT","LICENSE","LICENSE-APACHE","COPYING","LICENSE-UNICODE","NOTICE") if (folder/x).is_file()]
    if package["name"] == "flatbuffers":
        print("Copyright 2018 Google Inc. All rights reserved.")
        files.append(pathlib.Path("assets/licenses/flatbuffers-APACHE.txt"))
    elif package["name"] == "seahash":
        print("SeaHash contributors:", ", ".join(package["authors"]))
        files.append(pathlib.Path("assets/licenses/seahash-MIT.txt"))
    if not files:
        raise ValueError(f"Missing notice for {package['name']}")
    for path in files:
        print(path.read_text(encoding="utf-8"))
