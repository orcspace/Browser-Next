# Assembles the portable folder dist/QBrowser and dist/QBrowser-<version>-portable.zip
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$out = "dist\QBrowser"
if (Test-Path dist) { Remove-Item dist -Recurse -Force }
New-Item -ItemType Directory -Force $out, "$out\mods", "$out\extensions" | Out-Null

Copy-Item target\release\QBrowser.exe $out
Copy-Item src\default_config.toml "$out\qbrowser.toml"
Copy-Item README.md $out
Copy-Item docs $out\docs -Recurse
Copy-Item examples\mods "$out\mods-examples" -Recurse

Compress-Archive -Path $out -DestinationPath "dist\QBrowser-$version-portable.zip"
Write-Host "Packaged QBrowser $version"
