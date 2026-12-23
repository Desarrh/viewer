# Prepare une version, sans rien pousser ni publier.
#   powershell -NoProfile -ExecutionPolicy Bypass -File livrer.ps1            compile, controle, range dans dist\pack<version>\
#   powershell -NoProfile -ExecutionPolicy Bypass -File livrer.ps1 -Poser     pose ce paquet dans dist\, l'ancien exe garde a cote
#   powershell -NoProfile -ExecutionPolicy Bypass -File livrer.ps1 -Verifier <fichier>   le controle seul
# Le controle refuse tout fichier qui contient un chemin de cette machine (nom d'utilisateur Windows,
# dossier des applis) : Rust laisse sinon dans l'exe le chemin de chaque bibliotheque.
param([switch]$Poser, [string[]]$Verifier)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$applis = Split-Path $PSScriptRoot
$latin = [Text.Encoding]::GetEncoding(28591)

# Le nom compte s'il suit une barre de chemin : seul, il peut faire partie d'un mot ordinaire.
$motifs = foreach ($t in @('\' + $env:USERNAME; '\' + (Split-Path $env:USERPROFILE -Leaf); $applis) | Select-Object -Unique) {
    foreach ($zero in '', '\x00') {
        $o = if ($zero) { $t } else { $latin.GetString([Text.Encoding]::UTF8.GetBytes($t)) }
        ($o.ToCharArray() | ForEach-Object { if ($_ -eq '\') { '[\\/]' } else { [regex]::Escape([string]$_) } }) -join $zero
    }
}
function Test-Traces([string[]]$fichiers) {
    foreach ($f in $fichiers) {
        $texte = $latin.GetString([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $f).Path))
        $n = 0
        foreach ($m in $motifs) { $n += [regex]::Matches($texte, $m, 'IgnoreCase, CultureInvariant').Count }
        if ($n) { Write-Output "REFUSE : $n chemin(s) de cette machine dans $f"; exit 1 }
        Write-Output "0 chemin de cette machine : $f"
    }
}
if ($Verifier) { Test-Traces $Verifier; exit 0 }

$v = [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
$pack = "dist\pack$($v -replace '\.')"
$zip = "viewer-v$v-windows-x64.zip"
$exes = 'Viewer.exe', 'lecteur-universel.exe'   # le second nom sert encore a Files

if ($Poser) {
    Test-Traces ($exes + 'README.md' | ForEach-Object { "$pack\$_" })
    $avant = if (Test-Path 'dist\Viewer.exe') { (Get-Item 'dist\Viewer.exe').VersionInfo.ProductVersion }
    if ($avant -eq $v) { Write-Output "$v est deja dans dist"; exit 1 }
    foreach ($e in $exes) { if (Test-Path ("dist\$e" -replace '\.exe$', ".ancien-v$avant.exe")) { Write-Output "l'ancien $avant est deja garde"; exit 1 } }
    foreach ($e in $exes) {
        if (Test-Path "dist\$e") { Rename-Item "dist\$e" ($e -replace '\.exe$', ".ancien-v$avant.exe") }
        Copy-Item "$pack\$e" "dist\$e"
    }
    Copy-Item "$pack\$zip", "$pack\SHA256SUMS" dist
    Write-Output "$v posee dans dist, $avant gardee a cote"
    exit 0
}

if (Test-Path '.cargo\config.toml') { Write-Output 'REFUSE : .cargo\config.toml remplace le socle publie'; exit 1 }
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
# la derniere regle qui convient l'emporte
$env:CARGO_ENCODED_RUSTFLAGS = ("$env:USERPROFILE=~", "$cargo=cargo", "$applis=copper" | ForEach-Object { "--remap-path-prefix=$_" }) -join [char]0x1f
$lanceur = "$applis\outils\cargo2.ps1"
if (Test-Path $lanceur) { & $lanceur build --release --locked } else { cargo build --release --locked }
if ($LASTEXITCODE) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force $pack | Out-Null
foreach ($e in $exes) { Copy-Item 'target\release\Viewer.exe' "$pack\$e" -Force }
Copy-Item README.md, LICENSE $pack -Force
Test-Traces ($exes + 'README.md' | ForEach-Object { "$pack\$_" })
Compress-Archive -Force -Path "$pack\Viewer.exe", "$pack\README.md", "$pack\LICENSE" -DestinationPath "$pack\$zip"
$sommes = foreach ($f in $exes + $zip) { '{0}  {1}' -f (Get-FileHash "$pack\$f" -Algorithm SHA256).Hash.ToLower(), $f }
[IO.File]::WriteAllText("$PSScriptRoot\$pack\SHA256SUMS", ($sommes -join "`n") + "`n")
$sommes
