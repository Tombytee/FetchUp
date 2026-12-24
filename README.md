# FetchUp

Grab the latest Windows build from any public GitHub repository.

## Download
Get the newest **Setup** (installer) or **Portable** exe from [Releases](https://github.com/Tombytee/FetchUp/releases/latest).
Portable needs Microsoft WebView2, which Windows 11 and current Windows 10 already include.
The builds are not code-signed, so SmartScreen may warn on first run ("More info" then "Run anyway").

## Releasing
Every push builds both files and publishes the next `v0.2.x` release, starting at `v0.2.0`.
The patch number is picked from existing tags. Nothing to edit by hand.
