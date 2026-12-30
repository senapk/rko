param([string]$Tag)

$ErrorActionPreference = 'Stop'
$repository = if ($env:RKO_REPOSITORY) { $env:RKO_REPOSITORY } else { 'senapk/rko' }
if ($repository -notmatch '\A[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+\z') {
    throw 'Use DONO/REPOSITORIO em RKO_REPOSITORY.'
}
if ($Tag -and $Tag -notmatch '\Av[0-9]+\.[0-9]+\.[0-9]+\z') {
    throw 'Informe uma tag no formato vMAJOR.MINOR.PATCH.'
}

$architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
switch ($architecture.ToString()) {
    'X64' { $asset = 'rko-x86_64-pc-windows-msvc.exe' }
    'Arm64' { $asset = 'rko-aarch64-pc-windows-msvc.exe' }
    default { throw "Windows $architecture sem binário publicado." }
}

$destination = if ($env:RKO_INSTALL_DIR) {
    $env:RKO_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA 'rko\bin'
}
$destination = (New-Item -ItemType Directory -Path $destination -Force).FullName
$staging = Join-Path $destination ('.rko-install-' + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $staging | Out-Null
$release = if ($Tag) { "download/$Tag" } else { 'latest/download' }
$base = "https://github.com/$repository/releases/$release"
$download = Join-Path $staging 'rko.exe'
$checksum = Join-Path $staging 'rko.sha256'
$installed = Join-Path $destination 'rko.exe'

try {
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset.sha256" -OutFile $checksum
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $download
    $expected = (Get-Content -LiteralPath $checksum -Raw).Trim()
    if ($expected -notmatch '\A[0-9a-f]{64}\z' -or
        (Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash -ne $expected) {
        throw 'O checksum do binário não confere.'
    }
    $version = & $download --version
    if ($LASTEXITCODE -ne 0 -or $version -notmatch '\Arko [0-9]+\.[0-9]+\.[0-9]+\z' -or
        ($Tag -and $version -ne "rko $($Tag.Substring(1))")) {
        throw 'Versão do binário inválida.'
    }
    if ([IO.File]::Exists($installed)) {
        [IO.File]::Replace($download, $installed, [NullString]::Value)
    } else {
        [IO.File]::Move($download, $installed)
    }
    $manifest = Join-Path $destination 'rko.install.toml'
    $manifestStaging = Join-Path $staging 'rko.install.toml'
    [IO.File]::WriteAllText($manifestStaging, "method = `"managed`"`nbinary = `"rko.exe`"`n", [Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $manifestStaging -Destination $manifest -Force
    Write-Output "$version instalado em $installed"
    if (($env:Path -split ';') -notcontains $destination) {
        Write-Output "Adicione $destination ao PATH do seu usuário."
    }
} finally {
    Remove-Item -LiteralPath $staging -Recurse -Force
}
