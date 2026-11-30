<#
.SYNOPSIS
  Telecharge une couche de photos aeriennes DETAILLEES (BD ORTHO, IGN, Licence Ouverte) autour de l'aerodrome de Lyon-Corbas.

.DESCRIPTION
  Produit dans data\ortho-detail\ des tuiles <ix>_<iy>.jpg de 1600 m de cote (par defaut 3200 x 3200 pixels = 0,5 m par
  pixel), alignees sur l'origine locale (l'aerodrome) comme les tuiles de relief, et un origine.txt dont `cellules` x
  `maille` vaut 1600 m. fg-rendu lit cette couche en priorite quand elle existe ; la couche large (data\ortho) sert hors de
  sa couverture. Par defaut les 16 tuiles autour de l'origine (ix, iy dans {-2..1}) : un carre de 6,4 km, environ 24 Mo.
  Pour reduire a 3,2 km (4 tuiles, 6 Mo) :
    powershell -ExecutionPolicy Bypass -File tools	elecharger-ortho-detail.ps1 -IxMin -1 -IxMax 0 -IyMin -1 -IyMax 0
  Un fichier deja present et assez lourd est conserve : relancer le script reprend ou il s'est arrete.
  Donnees : IGN, BD ORTHO, Licence Ouverte Etalab 2.0 (mention a conserver : "Source : IGN").

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-ortho-detail.ps1
#>
param(
    [string]$DossierMnt = "data\mnt",
    [string]$Dossier = "data\ortho-detail",
    [int]$Pixels = 3200,
    [int]$IxMin = -2,
    [int]$IxMax = 1,
    [int]$IyMin = -2,
    [int]$IyMax = 1
)

$ErrorActionPreference = "Stop"
$cote = 1600.0
$ci = [Globalization.CultureInfo]::InvariantCulture
$origine = Join-Path $DossierMnt "origine.txt"
if (-not (Test-Path $origine)) { throw "Lancer d'abord tools\telecharger-mnt.ps1 (fichier $origine introuvable)." }
$meta = @{}
Get-Content $origine | ForEach-Object { if ($_ -match "^(\w+)=(.+)$") { $meta[$Matches[1]] = [double]::Parse($Matches[2], $ci) } }
New-Item -ItemType Directory -Force $Dossier | Out-Null
# origine.txt de la couche : meme origine, mais cellules x maille = 1600 m (la taille des tuiles de detail).
$lignes = @(
    ("origine_x=" + $meta["origine_x"].ToString($ci)),
    ("origine_y=" + $meta["origine_y"].ToString($ci)),
    "maille=25",
    "cellules=64"
)
Set-Content -Path (Join-Path $Dossier "origine.txt") -Value $lignes -Encoding ASCII

$total = ($IxMax - $IxMin + 1) * ($IyMax - $IyMin + 1); $fait = 0; $nouvelles = 0
foreach ($iy in $IyMin..$IyMax) {
    foreach ($ix in $IxMin..$IxMax) {
        $fait++
        $nom = "${ix}_${iy}"
        $fichier = Join-Path $Dossier "$nom.jpg"
        if ((Test-Path $fichier) -and ((Get-Item $fichier).Length -gt 300000)) { continue }
        $x0 = $meta["origine_x"] + $ix * $cote; $y0 = $meta["origine_y"] + $iy * $cote
        $bbox = ("{0},{1},{2},{3}" -f $x0.ToString($ci), $y0.ToString($ci), ($x0 + $cote).ToString($ci), ($y0 + $cote).ToString($ci))
        $url = "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX=$bbox&WIDTH=$Pixels&HEIGHT=$Pixels&FORMAT=image/jpeg"
        $ok = $false
        foreach ($essai in 1..4) {
            & curl.exe -s -f -m 180 -o "$fichier.part" $url
            if ($LASTEXITCODE -eq 0 -and (Test-Path "$fichier.part") -and ((Get-Item "$fichier.part").Length -gt 300000)) { $ok = $true; break }
            Start-Sleep -Seconds (3 * $essai)
        }
        if (-not $ok) { Remove-Item "$fichier.part" -ErrorAction SilentlyContinue; Write-Warning "Tuile $nom : echec (relancer le script)."; continue }
        Move-Item -Force "$fichier.part" $fichier
        $nouvelles++
        Write-Host ("[{0}/{1}] photo {2} telechargee ({3:N1} Mo)" -f $fait, $total, $nom, ((Get-Item $fichier).Length / 1MB))
        Start-Sleep -Milliseconds 400
    }
}
$presentes = (Get-ChildItem $Dossier -Filter *.jpg).Count
Write-Host ("Termine : {0} photos dans {1} ({2} nouvelles). Source : IGN, BD ORTHO, Licence Ouverte." -f $presentes, $Dossier, $nouvelles)
