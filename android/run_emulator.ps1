# Lanza el emulador MonoDrop_Pixel, instala el APK debug y abre la app automáticamente
$ErrorActionPreference = "Stop"
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$adb = "$sdk\platform-tools\adb.exe"
$emu = "$sdk\emulator\emulator.exe"

$apk = Get-ChildItem -Path "$PSScriptRoot\app\build\outputs\apk\debug" -Filter "*x86_64*.apk" | Select-Object -First 1
if (-not $apk) {
    $apk = Get-ChildItem -Path "$PSScriptRoot\app\build\outputs\apk\debug" -Filter "*universal*.apk" | Select-Object -First 1
}
if (-not $apk) {
    Write-Error "No se encontró el APK debug. Ejecuta primero: gradle assembleDebug"
    exit 1
}

$devices = & $adb devices
if ($devices -notmatch "emulator-") {
    Write-Host "Iniciando emulador MonoDrop_Pixel..."
    Start-Process -FilePath $emu -ArgumentList "-avd", "MonoDrop_Pixel", "-no-snapshot-load"
}

Write-Host "Esperando a que Android termine de arrancar..."
& $adb wait-for-device
while ((& $adb shell getprop sys.boot_completed).Trim() -ne "1") {
    Start-Sleep -Seconds 2
}

Write-Host "Instalando $($apk.Name)..."
& $adb install -r $apk.FullName
Write-Host "Abriendo MonoDrop..."
& $adb shell am start -n "com.copledot.monodrop.debug/com.copledot.monodrop.MainActivity"
