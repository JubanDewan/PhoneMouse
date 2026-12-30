$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$DistDir = Join-Path (Split-Path -Parent $Root) "dist"
$BuildDir = Join-Path $Root "build"
$GenDir = Join-Path $BuildDir "gen"
$ClassDir = Join-Path $BuildDir "classes"
$DexDir = Join-Path $BuildDir "dex"

$Sdk = if ($env:ANDROID_HOME) {
    $env:ANDROID_HOME
} elseif ($env:ANDROID_SDK_ROOT) {
    $env:ANDROID_SDK_ROOT
} else {
    "$env:LOCALAPPDATA\Android\Sdk"
}

if (-not (Test-Path $Sdk)) {
    throw "Android SDK not found at '$Sdk'. Set ANDROID_HOME first."
}

# Pick the highest installed build-tools version containing aapt2, d8, zipalign, and apksigner
$BuildToolsRoot = Join-Path $Sdk "build-tools"
$BuildToolsDir = Get-ChildItem -Directory $BuildToolsRoot -ErrorAction Stop |
    Where-Object {
        (Test-Path (Join-Path $_.FullName "aapt2.exe")) -and
        (Test-Path (Join-Path $_.FullName "d8.bat")) -and
        (Test-Path (Join-Path $_.FullName "zipalign.exe")) -and
        (Test-Path (Join-Path $_.FullName "apksigner.bat"))
    } |
    Sort-Object {
        $ver = $_.Name -replace '[^0-9.]', ''
        try { [version]$ver } catch { [version]"0.0.0" }
    } -Descending |
    Select-Object -First 1

if (-not $BuildToolsDir) {
    throw "No valid Android build-tools found under '$BuildToolsRoot'."
}
$BuildTools = $BuildToolsDir.FullName

# Pick the highest installed Android platform (API >= 30 required for WindowInsets API)
$PlatformsRoot = Join-Path $Sdk "platforms"
$PlatformDir = Get-ChildItem -Directory $PlatformsRoot -Filter "android-*" -ErrorAction Stop |
    Where-Object { Test-Path (Join-Path $_.FullName "android.jar") } |
    Sort-Object {
        $num = ($_.Name -replace '^android-', '') -replace '[^0-9.].*$', ''
        try { [double]$num } catch { 0 }
    } -Descending |
    Select-Object -First 1

if (-not $PlatformDir) {
    throw "No Android platform android.jar found under '$PlatformsRoot'."
}
$PlatformJar = Join-Path $PlatformDir.FullName "android.jar"

Write-Host "Using Android SDK: $Sdk"
Write-Host "Using build-tools: $($BuildToolsDir.Name)"
Write-Host "Using platform:    $($PlatformDir.Name)"

$Aapt2 = Join-Path $BuildTools "aapt2.exe"
$D8 = Join-Path $BuildTools "d8.bat"
$ZipAlign = Join-Path $BuildTools "zipalign.exe"
$ApkSigner = Join-Path $BuildTools "apksigner.bat"

New-Item -ItemType Directory -Force $DistDir, $GenDir, $ClassDir, $DexDir | Out-Null
Remove-Item -Recurse -Force "$ClassDir\*", "$DexDir\*" -ErrorAction SilentlyContinue

Write-Host "[1/6] Compiling Android resources with aapt2..."
& $Aapt2 compile --dir (Join-Path $Root "res") -o (Join-Path $BuildDir "res.zip")
if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

Write-Host "[2/6] Linking resources and generating R.java..."
$UnalignedApk = Join-Path $BuildDir "unaligned.apk"
& $Aapt2 link `
    -o $UnalignedApk `
    -I $PlatformJar `
    --manifest (Join-Path $Root "AndroidManifest.xml") `
    --java $GenDir `
    --min-sdk-version 24 `
    --target-sdk-version 35 `
    (Join-Path $BuildDir "res.zip")
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

Write-Host "[3/6] Compiling Java sources..."
$JavaFiles = @(Get-ChildItem -Recurse -Path $GenDir -Filter "*.java" | Select-Object -ExpandProperty FullName)
$JavaFiles += @(Get-ChildItem -Recurse -Path (Join-Path $Root "src") -Filter "*.java" | Select-Object -ExpandProperty FullName)
& javac -source 11 -target 11 -encoding UTF-8 -classpath $PlatformJar -d $ClassDir $JavaFiles
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

Write-Host "[4/6] Converting .class bytecode to classes.dex with d8..."
$ClassFiles = @(Get-ChildItem -Recurse -Path $ClassDir -Filter "*.class" | Select-Object -ExpandProperty FullName)
& $D8 --min-api 24 --lib $PlatformJar --output $DexDir $ClassFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

Write-Host "[5/6] Packaging classes.dex and aligning APK..."
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$Zip = [System.IO.Compression.ZipFile]::Open($UnalignedApk, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    $Existing = $Zip.GetEntry("classes.dex")
    if ($Existing) { $Existing.Delete() }
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
        $Zip,
        (Join-Path $DexDir "classes.dex"),
        "classes.dex",
        [System.IO.Compression.CompressionLevel]::Optimal
    ) | Out-Null
} finally {
    $Zip.Dispose()
}

$AlignedApk = Join-Path $BuildDir "aligned.apk"
& $ZipAlign -f -p 4 $UnalignedApk $AlignedApk
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }

Write-Host "[6/6] Signing APK with apksigner..."
$Keystore = if ($env:KEYSTORE_PATH) { $env:KEYSTORE_PATH } else { Join-Path $BuildDir "phonemouse-local.jks" }
$StorePass = if ($env:KEYSTORE_PASS) { $env:KEYSTORE_PASS } else { "phonemouse" }
$KeyPass = if ($env:KEY_PASS) { $env:KEY_PASS } else { $StorePass }
$KeyAlias = if ($env:KEY_ALIAS) { $env:KEY_ALIAS } else { "phonemouse" }

if (-not (Test-Path $Keystore)) {
    & keytool -genkeypair -v `
        -keystore $Keystore `
        -storepass $StorePass `
        -keypass $KeyPass `
        -alias $KeyAlias `
        -keyalg RSA -keysize 2048 -validity 10000 `
        -dname "CN=PhoneMouse, OU=Local, O=PhoneMouse, L=Local, S=Local, C=ID"
    if ($LASTEXITCODE -ne 0) { throw "keytool failed" }
}

$OutApk = Join-Path $DistDir "PhoneMouse.apk"
& $ApkSigner sign `
    --ks $Keystore `
    --ks-pass "pass:$StorePass" `
    --key-pass "pass:$KeyPass" `
    --ks-key-alias $KeyAlias `
    --out $OutApk `
    $AlignedApk
if ($LASTEXITCODE -ne 0) { throw "apksigner failed" }

Write-Host "Verifying signed APK..."
& $ApkSigner verify --print-certs $OutApk
if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed" }

Get-Item $OutApk | Select-Object Name, Length, FullName
