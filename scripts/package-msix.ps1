[CmdletBinding()]
param(
    [string]$Binary = "target/release/lumen.exe",
    [string]$OutputDir = "dist",
    [string]$Publisher = "CN=LumenDevelopment",
    [string]$Identity = "Lumen.Search",
    [string]$CertificatePath = "",
    [string]$CertificatePassword = ""
)
$ErrorActionPreference = "Stop"
$repo = Split-Path $PSScriptRoot -Parent
$output = [IO.Path]::GetFullPath($OutputDir)
New-Item -ItemType Directory -Force $output | Out-Null
$stage = Join-Path ([IO.Path]::GetTempPath()) ("lumen-msix-" + [guid]::NewGuid())
try {
    $version = (& python (Join-Path $PSScriptRoot "prepare-msix.py") --binary $Binary --output $stage --publisher $Publisher --identity $Identity | Select-Object -Last 1)
    if ($LASTEXITCODE -ne 0) { throw "MSIX staging failed" }
    $sdk = Join-Path ${env:ProgramFiles(x86)} "Windows Kits/10/bin"
    $makeappx = Get-ChildItem "$sdk/*/x64/makeappx.exe" | Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $makeappx) { throw "Install the Windows 10/11 SDK (MakeAppx and SignTool)" }
    $suffix = if ($CertificatePath) { "" } else { "-unsigned" }
    $package = Join-Path $output "lumen-$version-x64$suffix.msix"
    # Deliberately retain MakeAppx's semantic validation (no /nv).
    & $makeappx.FullName pack /o /d $stage /p $package
    if ($LASTEXITCODE -ne 0) { throw "MakeAppx validation/packing failed" }
    if ($CertificatePath) {
        $signtool = Join-Path $makeappx.DirectoryName "signtool.exe"
        & $signtool sign /fd SHA256 /f $CertificatePath /p $CertificatePassword $package
        if ($LASTEXITCODE -ne 0) { throw "MSIX signing failed; publisher must match the certificate subject" }
    }
    $hash = (Get-FileHash -Algorithm SHA256 $package).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($package))" | Set-Content -Encoding utf8 ("$package.sha256")
    Write-Output $package
} finally {
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
}
