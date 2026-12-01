<#
.SYNOPSIS
  Telecharge le catalogue de textures ambientCG (CC0) decrit par assets\textures\manifeste-ambientcg.json.

.DESCRIPTION
  Pour chaque materiau du manifeste : telecharge <id>_<palier>-JPG.zip depuis ambientCG, verifie son SHA-256, puis
  n'extrait que les cartes utiles dans assets\textures\catalogue\<id>\ :

    <id>_color.jpg      carte Color
    <id>_normal.jpg     carte NormalGL (convention OpenGL, celle de Bevy)
    <id>_rugosite.jpg   carte Roughness
    <id>_ao.jpg         carte AmbientOcclusion (absente pour les materiaux qui n'en ont pas : voir "cartes" du manifeste)

  Le dossier assets\textures\catalogue\ est ignore par git (voir .gitignore) : on ne versionne que le manifeste.
  Licence : CC0 1.0 Universal (https://docs.ambientcg.com/license/). Voir assets\REGISTRE.md.

  Verification : l'empreinte SHA-256 du manifeste est celle du zip 2K. Si l'empreinte calculee differe, le zip est
  REFUSE (supprime, rien n'est extrait) et le script se termine en erreur. Pour -Palier 1K ou 4K, le manifeste ne
  contient pas d'empreinte : le zip est alors accepte sans verification (avertissement "NON VERIFIE") et l'empreinte
  calculee est affichee.

  Reprise : un materiau deja extrait au bon palier (fichier palier.txt) est saute. Un telechargement interrompu laisse
  un fichier .part, ecarte au lancement suivant. Aucun contournement de protection : en cas d'erreur HTTP (403, 429...),
  le materiau est note en echec dans le resume et le script continue avec les suivants.

  Budget disque indicatif (zips temporaires supprimes apres extraction) : voir "taille_zip_octets" du manifeste.

.PARAMETER Palier
  Resolution : 1K, 2K (defaut) ou 4K. Le palier 4K pese environ 4 fois le 2K : verifier l'espace disque.

.PARAMETER Categorie
  Limite a une ou plusieurs categories : mur, toit, sol, route (par exemple -Categorie sol,route).

.PARAMETER Dossier
  Dossier de destination (defaut : assets\textures\catalogue, relatif a la racine du depot).

.PARAMETER Manifeste
  Chemin du manifeste (defaut : assets\textures\manifeste-ambientcg.json).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-textures.ps1
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-textures.ps1 -Palier 1K -Categorie sol,route
#>
param(
    [ValidateSet("1K", "2K", "4K")]
    [string]$Palier = "2K",
    [string[]]$Categorie = @(),
    [string]$Dossier = "",
    [string]$Manifeste = ""
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
if ($Dossier -eq "") { $Dossier = Join-Path $racine "assets\textures\catalogue" }
if ($Manifeste -eq "") { $Manifeste = Join-Path $racine "assets\textures\manifeste-ambientcg.json" }
if (-not (Test-Path $Manifeste)) { throw "Manifeste introuvable : $Manifeste" }
Add-Type -AssemblyName System.IO.Compression.FileSystem

# Avec -File, "-Categorie sol,route" arrive en un seul texte : on le redecoupe.
$Categorie = @($Categorie | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" })
foreach ($c in $Categorie) {
    if (@("mur", "toit", "sol", "route") -notcontains $c) { throw "Categorie inconnue '$c' (attendu : mur, toit, sol, route)." }
}

# Carte du manifeste -> suffixe dans le zip (ambientCG) et nom du fichier extrait.
$cartes = @{
    "Color"            = "_color.jpg"
    "NormalGL"         = "_normal.jpg"
    "Roughness"        = "_rugosite.jpg"
    "AmbientOcclusion" = "_ao.jpg"
}

$utf8 = New-Object Text.UTF8Encoding($false)
# Windows PowerShell 5.1 renvoie le tableau JSON en un seul objet : on le deroule en passant par le pipeline.
$lu = ConvertFrom-Json ([IO.File]::ReadAllText($Manifeste, $utf8))
$entrees = @($lu | ForEach-Object { $_ })
if ($Categorie.Count -gt 0) { $entrees = @($entrees | Where-Object { $Categorie -contains $_.categorie }) }
New-Item -ItemType Directory -Force $Dossier | Out-Null

$telecharges = 0; $sautes = 0; $echecs = @(); $octets = [int64]0; $n = 0
$agent = "Mozilla/5.0 (flight-glider texture downloader)"

foreach ($e in $entrees) {
    $n++
    $id = $e.id
    $cible = Join-Path $Dossier $id
    $marque = Join-Path $cible "palier.txt"
    $etiquette = "[{0}/{1}] {2} ({3})" -f $n, $entrees.Count, $id, $e.categorie

    # Deja extrait au bon palier : on saute.
    if ((Test-Path $marque) -and ((Get-Content $marque -Raw).Trim() -eq $Palier)) {
        $complet = $true
        foreach ($carte in $e.cartes) { if (-not (Test-Path (Join-Path $cible ($id + $cartes[$carte])))) { $complet = $false } }
        if ($complet) { $sautes++; Write-Host "$etiquette : deja present, saute."; continue }
    }

    $url = $e.url -replace "_2K-JPG\.zip$", "_$Palier-JPG.zip"
    $zip = Join-Path $Dossier "$id.zip.part"
    $temp = Join-Path $Dossier "$id.extraction"
    try {
        Remove-Item $zip -Force -ErrorAction SilentlyContinue
        Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
        & curl.exe -s -S -L -f -m 900 -A $agent -o $zip $url
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path $zip)) { throw "telechargement refuse ou interrompu (curl code $LASTEXITCODE) : $url" }

        $taille = (Get-Item $zip).Length
        $empreinte = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLowerInvariant()
        if ($Palier -eq "2K") {
            if ($empreinte -ne $e.sha256_zip.ToLowerInvariant()) {
                throw "SHA-256 DIFFERENT, zip refuse (attendu $($e.sha256_zip), obtenu $empreinte)."
            }
            if ($taille -ne [int64]$e.taille_zip_octets) {
                throw "taille differente du manifeste ($taille octets au lieu de $($e.taille_zip_octets)), zip refuse."
            }
        }
        else {
            Write-Warning "$id : empreinte du palier $Palier absente du manifeste (NON VERIFIE). SHA-256 calcule : $empreinte"
        }

        # Extraction des seules cartes voulues, dans un dossier temporaire puis renommage.
        New-Item -ItemType Directory -Force $temp | Out-Null
        $archive = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            foreach ($carte in $e.cartes) {
                $entree = $archive.Entries | Where-Object { $_.Name -like "*_$carte.jpg" } | Select-Object -First 1
                if ($null -eq $entree) { throw "carte $carte absente du zip." }
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entree, (Join-Path $temp ($id + $cartes[$carte])), $true)
            }
        }
        finally { $archive.Dispose() }
        [IO.File]::WriteAllText((Join-Path $temp "palier.txt"), $Palier, $utf8)

        Remove-Item $cible -Recurse -Force -ErrorAction SilentlyContinue
        Move-Item $temp $cible
        $telecharges++; $octets += $taille
        Write-Host ("{0} : OK, {1:N1} Mo, SHA-256 {2}" -f $etiquette, ($taille / 1MB), $empreinte.Substring(0, 12))
    }
    catch {
        $echecs += "$id : $($_.Exception.Message)"
        Write-Warning "$etiquette : ECHEC - $($_.Exception.Message)"
        Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
    finally {
        Remove-Item $zip -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 500
}

Write-Host ""
Write-Host ("Resume ({0}) : {1} materiaux dans le manifeste, {2} telecharges ({3:N0} Mo de zips), {4} sautes (deja la), {5} echecs." -f $Palier, $entrees.Count, $telecharges, ($octets / 1MB), $sautes, $echecs.Count)
if ($echecs.Count -gt 0) {
    $echecs | ForEach-Object { Write-Host "  ECHEC $_" }
    exit 1
}
Write-Host "Source : ambientCG (CC0 1.0 Universal, https://docs.ambientcg.com/license/). Destination : $Dossier"
