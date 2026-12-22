# Builds the plugin and installs it into the Elgato Stream Deck app (Windows).
#
#   powershell -ExecutionPolicy Bypass -File scripts\install.ps1
#
# The Stream Deck app is stopped during the copy (the binary is locked while it
# runs), then restarted.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$Id = 'jaipasdblazz.banana-deck.sdPlugin'
# Identifiers used before BananaDeck.
$OldDests = 'jaipasdblazz.blend-my-deck', 'com.jaipasdblazz.b3d-st' |
	ForEach-Object { Join-Path $env:APPDATA "Elgato\StreamDeck\Plugins\$_.sdPlugin" }
$Src = "plugin\$Id"
$Dest = Join-Path $env:APPDATA "Elgato\StreamDeck\Plugins\$Id"

cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed: nothing installed' }
New-Item -ItemType Directory -Force "$Src\bin" | Out-Null
Copy-Item target\release\banana-deck.exe "$Src\bin\banana-deck.exe" -Force

$App = Get-Process StreamDeck -ErrorAction SilentlyContinue
if ($App) { $Exe = $App.Path; $App | Stop-Process -Force; Start-Sleep 1 }

if (Test-Path $Dest) { Remove-Item $Dest -Recurse -Force }
Copy-Item $Src $Dest -Recurse
Write-Host "Installed: $Dest"
foreach ($OldDest in $OldDests | Where-Object { Test-Path $_ }) {
	Remove-Item $OldDest -Recurse -Force
	Write-Host 'Old plugin removed. Its keys no longer work: use the profiles bundled with the new one.'
}

if ($Exe) { Start-Process $Exe; Write-Host 'Stream Deck app restarted.' }
