# Captures the "phone remote" scene: the PC window while remote_demo.mjs drives Rust Sonar through
# the remote listener, exactly as the Android app does. See docs/media/video/README.md.
param([string]$Out = (Join-Path $PSScriptRoot 'cap\remote'))
$here = $PSScriptRoot
$exe = 'C:\Program Files\Rust Sonar\rust_sonar.exe'
$local = 'http://127.0.0.1:7878'
$remote = Invoke-RestMethod "$local/api/ui/remote"
if (-not $remote.status.running) { throw 'Turn on Settings -> Remote control first.' }
$token = ([uri]$remote.pair_url).Query.TrimStart('?').Split('&') | Where-Object { $_ -like 'token=*' } | ForEach-Object { $_.Substring(6) }
Remove-Item -Recurse -Force $Out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $Out | Out-Null

# Demo signals from a python.exe copy called Game.exe (see capture_all.ps1).
$py = Split-Path (Get-Command python).Source
$app = Join-Path $here 'demoapp'
New-Item -ItemType Directory -Force $app | Out-Null
Copy-Item "$py\python.exe" "$app\Game.exe" -Force
Copy-Item "$py\python3*.dll", "$py\vcruntime140*.dll" $app -Force
$env:PYTHONHOME = $py
$env:SIGNAL_MEDIA_GAIN = '0.05'
$sig = Start-Process "$app\Game.exe" -ArgumentList "`"$here\signals.py`" 40" -PassThru -WindowStyle Hidden
Remove-Item Env:PYTHONHOME, Env:SIGNAL_MEDIA_GAIN
Start-Sleep 3

$env:RUST_SONAR_LANG = 'en'
Remove-Item Env:RUST_SONAR_TAB -ErrorAction SilentlyContinue
$ui = Start-Process $exe -ArgumentList '--ui' -PassThru
Remove-Item Env:RUST_SONAR_LANG
Start-Sleep 5

$cap = Start-Process python -ArgumentList "`"$here\capture.py`" $($ui.Id) `"$Out`" 390 30" -PassThru -NoNewWindow
Start-Sleep 3   # capture.py maximises and waits 1.5 s before the first frame
node "$here\remote_demo.mjs" $token "$Out\recording.json"
$cap.WaitForExit()
Stop-Process -Id $ui.Id -ErrorAction SilentlyContinue
Stop-Process -Id $sig.Id -ErrorAction SilentlyContinue
"Frames and recording in $Out"
