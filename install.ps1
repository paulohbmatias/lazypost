$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$repo = "paulohbmatias/lazypost"
$target = "x86_64-pc-windows-msvc"
$version = if ($env:LAZYPOST_VERSION) { $env:LAZYPOST_VERSION } else { "latest" }
$dir = if ($env:LAZYPOST_INSTALL_DIR) { $env:LAZYPOST_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\lazypost" }
$base = if ($version -eq "latest") { "https://github.com/$repo/releases/latest/download" } else { "https://github.com/$repo/releases/download/$version" }

$asset = "lazypost-$target.zip"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("lazypost-" + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Write-Host "Downloading $asset"
    $archive = Join-Path $tmp $asset
    Invoke-WebRequest -UseBasicParsing "$base/$asset" -OutFile $archive
    Invoke-WebRequest -UseBasicParsing "$base/$asset.sha256" -OutFile "$archive.sha256"
    $expected = (Get-Content "$archive.sha256" -Raw).Trim().Split(" ")[0]
    $actual = (Get-FileHash $archive -Algorithm SHA256).Hash
    if ($expected -ne $actual) { throw "checksum mismatch for $asset" }

    Expand-Archive $archive -DestinationPath $tmp
    $unpacked = Join-Path $tmp "lazypost-$target"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $binary = Join-Path $dir "lazypost.exe"
    $old = Join-Path $dir "lazypost.old.exe"
    Remove-Item $old -Force -ErrorAction SilentlyContinue
    if (Test-Path $binary) { Move-Item $binary $old -Force }
    Copy-Item (Join-Path $unpacked "lazypost.exe") $binary
    Remove-Item $old -Force -ErrorAction SilentlyContinue
}
finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "Installed $(& $binary --version)"
Write-Host "Binary: $binary"
Write-Host "Guides: run lazypost docs"

$path = [Environment]::GetEnvironmentVariable("Path", "User")
if (($path -split ";") -notcontains $dir) {
    [Environment]::SetEnvironmentVariable("Path", (@($path, $dir) -ne "" -join ";"), "User")
    Write-Host "Added $dir to your PATH: open a new terminal to use it"
}
$env:Path = "$dir;$env:Path"
