# Captures the Rust Sonar window for the promo video. See docs/media/video/README.md.
# Needs Rust Sonar running (engine + virtual devices), Python with numpy, sounddevice and Pillow.
$here = $PSScriptRoot
$cap = Join-Path $here 'cap'
$exe = 'C:\Program Files\Rust Sonar\rust_sonar.exe'
Remove-Item -Recurse -Force $cap -ErrorAction SilentlyContinue

# The demo signals play from a copy of python.exe called Game.exe, so the app list shows "Game".
$py = Split-Path (Get-Command python).Source
$app = Join-Path $here 'demoapp'
New-Item -ItemType Directory -Force $app | Out-Null
Copy-Item "$py\python.exe" "$app\Game.exe" -Force
Copy-Item "$py\python3*.dll", "$py\vcruntime140*.dll" $app -Force
$env:PYTHONHOME = $py
$sig = Start-Process "$app\Game.exe" -ArgumentList "`"$here\signals.py`" 95" -PassThru -WindowStyle Hidden
Start-Sleep 3

foreach ($tab in 'mix', 'fader', 'juego', 'micro', 'ajustes') {
    $env:RUST_SONAR_LANG = 'en'
    if ($tab -in 'mix', 'fader') { Remove-Item Env:RUST_SONAR_TAB -ErrorAction SilentlyContinue } else { $env:RUST_SONAR_TAB = $tab }
    $p = Start-Process $exe -ArgumentList '--ui' -PassThru
    Start-Sleep 5
    if ($tab -eq 'fader') {
        # Game fader 100 -> 25 -> 100 while capturing (9 s).
        $down = 99..25 | Where-Object { $_ % 3 -eq 0 } | ForEach-Object { '0.{0:D2}' -f $_ }
        $up = 27..99 | Where-Object { $_ % 3 -eq 0 } | ForEach-Object { '0.{0:D2}' -f $_ }
        $vals = @('1.0') + $down + (@('0.25') * 20) + $up + @('1.0')
        $job = Start-Job -ScriptBlock {
            param($vals)
            Start-Sleep 2
            foreach ($v in $vals) {
                Invoke-RestMethod -Method Patch -Uri 'http://127.0.0.1:7878/api/channels/game' -ContentType 'application/json' -Body "{`"volume`":$v}" | Out-Null
                Start-Sleep -Milliseconds 60
            }
        } -ArgumentList (, $vals)
        python "$here\capture.py" $p.Id "$cap\$tab" 135 15
        $job | Wait-Job | Remove-Job
        Invoke-RestMethod -Method Patch -Uri 'http://127.0.0.1:7878/api/channels/game' -ContentType 'application/json' -Body '{"volume":1.0}' | Out-Null
    } else {
        python "$here\capture.py" $p.Id "$cap\$tab" 90 15
    }
    Stop-Process -Id $p.Id
    Start-Sleep 1
}
Remove-Item Env:RUST_SONAR_TAB, Env:RUST_SONAR_LANG, Env:PYTHONHOME -ErrorAction SilentlyContinue
Stop-Process -Id $sig.Id -ErrorAction SilentlyContinue
"Frames in $cap"
