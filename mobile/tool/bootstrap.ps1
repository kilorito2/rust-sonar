# Prepara mobile/ para compilar: genera lo que falta de Android/iOS con `flutter create` (sin pisar
# los archivos que ya están en el repo: AndroidManifest.xml, MainActivity.kt, network_security_config),
# agrega las claves de iOS al Info.plist y asegura minSdk 24 (lo pide mobile_scanner).
# Funciona en Windows y en Linux/macOS con pwsh (lo usa el CI: .github/workflows/mobile-apk.yml).
# Uso (desde la raíz del repo o desde mobile/):  powershell -ExecutionPolicy Bypass -File mobile\tool\bootstrap.ps1
$ErrorActionPreference = 'Stop'
$mobile = Split-Path -Parent $PSScriptRoot
Set-Location $mobile

if (-not (Get-Command flutter -ErrorAction SilentlyContinue)) {
    throw "No encuentro 'flutter'. Instalalo (https://docs.flutter.dev/get-started/install/windows) y volvé a correr este script."
}

# 1) Carpetas nativas que faltan. `flutter create .` no sobrescribe archivos existentes.
flutter create --org com.kilorito --project-name rust_sonar_remote --platforms android,ios .
if ($LASTEXITCODE -ne 0) { throw "flutter create falló" }
# El test de ejemplo que genera flutter create no aplica a esta app.
Remove-Item test/widget_test.dart -ErrorAction SilentlyContinue

# 2) iOS: permisos de red local, Bonjour y cámara.
$plist = 'ios/Runner/Info.plist'
if ((Test-Path $plist) -and -not (Select-String -Path $plist -Pattern 'NSBonjourServices' -Quiet)) {
    $keys = Get-Content tool/ios_info_plist_keys.xml -Raw
    $text = Get-Content $plist -Raw
    $i = $text.LastIndexOf('</dict>')
    $text = $text.Substring(0, $i) + $keys + $text.Substring($i)
    [IO.File]::WriteAllText((Resolve-Path $plist), $text, (New-Object Text.UTF8Encoding $false))
    Write-Host "Info.plist: claves de red local, Bonjour y cámara agregadas"
}

# 3) Android: minSdk 24 como mínimo.
$gradle = 'android/app/build.gradle.kts'
if (Test-Path $gradle) {
    $g = Get-Content $gradle -Raw
    if ($g -match 'minSdk = flutter\.minSdkVersion') {
        $g = $g -replace 'minSdk = flutter\.minSdkVersion', 'minSdk = maxOf(24, flutter.minSdkVersion)'
        [IO.File]::WriteAllText((Resolve-Path $gradle), $g, (New-Object Text.UTF8Encoding $false))
        Write-Host "build.gradle.kts: minSdk >= 24"
    }
}

# 4) Dependencias y textos ES/EN.
flutter pub get
if ($LASTEXITCODE -ne 0) { throw "flutter pub get falló" }
flutter gen-l10n
if ($LASTEXITCODE -ne 0) { throw "flutter gen-l10n falló" }
Write-Host "Listo. Siguiente: flutter analyze; flutter test; flutter build apk --release"
