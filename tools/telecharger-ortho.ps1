<#
.SYNOPSIS
  Telecharge les photos aeriennes (BD ORTHO, IGN, Licence Ouverte) de la region Lyon-Pilat depuis la Geoplateforme.

.DESCRIPTION
  Produit dans data\ortho\ des tuiles <ix>_<iy>.jpg qui recouvrent exactement les memes carres de 6,4 km que les tuiles
  de relief (tools\telecharger-mnt.ps1), avec le meme origine.txt. Par defaut 512 x 512 pixels par tuile (12,5 m par
  pixel) : le parametre -Pixels permet de monter (1024 = 6,25 m par pixel, 4 fois plus de memoire).
  Les quatre tuiles autour de l'origine sont plus fines (-PixelsCentre). Les fichiers deja presents sont conserves : relancer le script reprend ou il s'est arrete.
  Donnees : IGN, BD ORTHO, Licence Ouverte Etalab 2.0 (mention a conserver : "Source : IGN").

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-ortho.ps1
#>
param(
    [string]$DossierMnt = "data\mnt",
    [string]$Dossier = "data\ortho",
    [int]$Pixels = 512,
    # Les quatre tuiles autour de l'origine (l'aerodrome) sont telechargees plus finement : 2048 pixels = 3,1 m par pixel.
    [int]$PixelsCentre = 2048
)

$ErrorActionPreference = "Stop"
$origine = Join-Path $DossierMnt "origine.txt"
if (-not (Test-Path $origine)) { throw "Lancer d'abord tools\telecharger-mnt.ps1 (fichier $origine introuvable)." }
$meta = @{}
Get-Content $origine | ForEach-Object { if ($_ -match "^(\w+)=(.+)$") { $meta[$Matches[1]] = [double]::Parse($Matches[2], [Globalization.CultureInfo]::InvariantCulture) } }
$etendue = $meta["cellules"] * $meta["maille"]
New-Item -ItemType Directory -Force $Dossier | Out-Null
Copy-Item -Force $origine (Join-Path $Dossier "origine.txt")
$ci = [Globalization.CultureInfo]::InvariantCulture
$tuiles = Get-ChildItem $DossierMnt -Filter *.bil | ForEach-Object { $_.BaseName }
$total = $tuiles.Count; $fait = 0; $nouvelles = 0

foreach ($nom in $tuiles) {
    $fait++
    $ix, $iy = $nom -split "_" | ForEach-Object { [int]$_ }
    $fichier = Join-Path $Dossier "$nom.jpg"
    $centre = ($ix -in -1, 0) -and ($iy -in -1, 0)
    $px = if ($centre) { $PixelsCentre } else { $Pixels }
    # Une tuile centrale ne compte comme faite que si elle est assez lourde pour etre la version fine.
    $minimum = if ($centre) { 300000 } else { 2000 }
    if ((Test-Path $fichier) -and ((Get-Item $fichier).Length -gt $minimum)) { continue }
    $x0 = $meta["origine_x"] + $ix * $etendue; $y0 = $meta["origine_y"] + $iy * $etendue
    $bbox = ("{0},{1},{2},{3}" -f $x0.ToString($ci), $y0.ToString($ci), ($x0 + $etendue).ToString($ci), ($y0 + $etendue).ToString($ci))
    $url = "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX=$bbox&WIDTH=$px&HEIGHT=$px&FORMAT=image/jpeg"
    $ok = $false
    foreach ($essai in 1..4) {
        & curl.exe -s -f -m 120 -o "$fichier.part" $url
        if ($LASTEXITCODE -eq 0 -and (Test-Path "$fichier.part") -and ((Get-Item "$fichier.part").Length -gt 2000)) { $ok = $true; break }
        Start-Sleep -Seconds (3 * $essai)
    }
    if (-not $ok) { Remove-Item "$fichier.part" -ErrorAction SilentlyContinue; Write-Warning "Tuile $nom : echec (relancer le script)."; continue }
    Move-Item -Force "$fichier.part" $fichier
    $nouvelles++
    Write-Host ("[{0}/{1}] photo {2} telechargee" -f $fait, $total, $nom)
    Start-Sleep -Milliseconds 400
}
$presentes = (Get-ChildItem $Dossier -Filter *.jpg).Count
Write-Host ("Termine : {0} photos dans {1} ({2} nouvelles). Source : IGN, BD ORTHO, Licence Ouverte." -f $presentes, $Dossier, $nouvelles)