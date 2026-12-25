#!/bin/sh
# The engine is built here on Linux; the window in the Windows machine. usage: win/bygg.sh
cd "$(dirname "$0")/.." || exit 1; python3 win/words.py; ./win.sh build -p alcove-engine --release 2>&1 | grep -E '^(error|warning)|Finished' -A8 || exit 1
cp target/windows/x86_64-pc-windows-gnu/release/alcove_engine.dll win/app/; N=alcove-$(date +%s).tar; rm -rf /tmp/alcsnd; mkdir -p /tmp/alcsnd/sounds /tmp/alcsnd/tones; for f in data/tones/*.ogg; do ffmpeg -v error -y -i "$f" -ar 48000 "/tmp/alcsnd/tones/$(basename "$f" .ogg).wav"; done; for f in data/sounds/*.ogg; do ffmpeg -v error -y -i "$f" -ar 48000 "/tmp/alcsnd/sounds/$(basename "$f" .ogg).wav"; done; tar cf ~/Public/fluent/$N --exclude=bin --exclude=obj -C win/app . -C /tmp/alcsnd sounds tones; rm -r /tmp/alcsnd
python3 - "$N" <<'P'
import sys,os; sys.path.insert(0,os.path.expanduser("~/.cache/fluent")); from vm import run
print(run(rf"$env:DOTNET_CLI_TELEMETRY_OPTOUT=1; $env:DOTNET_NOLOGO=1; $env:NUGET_PACKAGES='C:\nuget'; $env:DOTNET_CLI_HOME='C:\dotnet'; Get-Process Alcove -EA SilentlyContinue | Stop-Process -Force; Start-Sleep -m 600; New-Item -ItemType Directory -Force C:\alcove\src|Out-Null; Set-Location C:\alcove\src; tar -xf \\10.0.2.4\qemu\fluent\{sys.argv[1]}; & C:\dotnet\dotnet.exe publish Alcove.csproj -c Release -p:Platform=x64 -o C:\alcove\ut -v q 2>&1 | Select-String 'error|warn|fel|Alcove ->' | Select -Unique -First 40 | %{{$_.Line -replace 'C:.alcove.src.',''}}; Get-ChildItem C:\alcove\ut -Recurse | Measure-Object Length -Sum | %{{[int]($_.Sum/1MB)}}",590))
P
rm -f ~/Public/fluent/$N
