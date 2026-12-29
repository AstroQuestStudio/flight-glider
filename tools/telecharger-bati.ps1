<#
.SYNOPSIS
  Telecharge les batiments (BD TOPO, IGN, Licence Ouverte) autour de Lyon-Corbas depuis la Geoplateforme (WFS).

.DESCRIPTION
  Produit dans data\bati\ des fichiers <ix>_<iy>.geojson (GeoJSON, Lambert-93 EPSG:2154) qui recouvrent exactement les
  memes carres de 6,4 km que les tuiles de relief (tools\telecharger-mnt.ps1), avec le meme origine.txt (copie de
  data\mnt). Couche WFS : BDTOPO_V3:batiment ; attributs gardes : cleabs, hauteur, nombre_d_etages,
  altitude_minimale_sol, les altitudes du toit, les materiaux, l'usage, la nature, l'annee, geometrie (Z compris).
  Un batiment a cheval sur deux tuiles figure dans les deux fichiers : fg-zone::bati::load_dir le dedoublonne (cleabs).
  Pagination par startIndex/count, triee par cleabs (pages stables). Un fichier n'est ecrit (puis renomme) que lorsque
  toutes ses pages sont recues : relancer le script reprend ou il s'est arrete (fichiers deja presents conserves).

  Par defaut : seulement les 4 tuiles autour de l'origine (ix, iy dans {-1, 0}). Pour etendre, par exemple de -3 a 2 :
    powershell -ExecutionPolicy Bypass -File tools\telecharger-bati.ps1 -IxMin -3 -IxMax 2 -IyMin -3 -IyMax 2

  Donnees : IGN, BD TOPO, Licence Ouverte Etalab 2.0 (mention a conserver : "Source : IGN").

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\telecharger-bati.ps1
#>
param(
    [string]$DossierMnt = "data\mnt",
    [string]$Dossier = "data\bati",
    [int]$IxMin = -1,
    [int]$IxMax = 0,
    [int]$IyMin = -1,
    [int]$IyMax = 0,
    # Objets par page (le service plafonne a 5000 d'apres les essais : verifie avec count=5000).
    [int]$Page = 5000
)

$ErrorActionPreference = "Stop"
$origine = Join-Path $DossierMnt "origine.txt"
if (-not (Test-Path $origine)) { throw "Lancer d'abord tools\telecharger-mnt.ps1 (fichier $origine introuvable)." }
$ci = [Globalization.CultureInfo]::InvariantCulture
$meta = @{}
Get-Content $origine | ForEach-Object { if ($_ -match "^(\w+)=(.+)$") { $meta[$Matches[1]] = [double]::Parse($Matches[2], $ci) } }
$etendue = $meta["cellules"] * $meta["maille"]
New-Item -ItemType Directory -Force $Dossier | Out-Null
Copy-Item -Force $origine (Join-Path $Dossier "origine.txt")
$utf8 = New-Object Text.UTF8Encoding($false)
$base = "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=BDTOPO_V3:batiment&SRSNAME=EPSG:2154&outputFormat=application/json&sortBy=cleabs&PROPERTYNAME=cleabs,hauteur,nombre_d_etages,altitude_minimale_sol,altitude_minimale_toit,altitude_maximale_toit,materiaux_des_murs,materiaux_de_la_toiture,usage_1,nature,date_d_apparition,construction_legere,geometrie"

$total = ($IxMax - $IxMin + 1) * ($IyMax - $IyMin + 1); $fait = 0; $nouvelles = 0
foreach ($iy in $IyMin..$IyMax) {
    foreach ($ix in $IxMin..$IxMax) {
        $fait++
        $fichier = Join-Path $Dossier "${ix}_${iy}.geojson"
        if ((Test-Path $fichier) -and ((Get-Item $fichier).Length -gt 0)) { continue }
        $x0 = $meta["origine_x"] + $ix * $etendue; $y0 = $meta["origine_y"] + $iy * $etendue
        $bbox = ("{0},{1},{2},{3},EPSG:2154" -f $x0.ToString($ci), $y0.ToString($ci), ($x0 + $etendue).ToString($ci), ($y0 + $etendue).ToString($ci))
        $part = "$fichier.part"
        $debut = 0; $nb = 0; $attendu = -1; $ok = $true
        $w = New-Object IO.StreamWriter($part, $false, $utf8)
        try {
            $w.Write('{"type":"FeatureCollection","features":[')
            $premier = $true
            while ($attendu -lt 0 -or $debut -lt $attendu) {
                $url = "$base&count=$Page&startIndex=$debut&BBOX=$bbox"
                $texte = $null
                foreach ($essai in 1..4) {
                    & curl.exe -s -f -m 180 -o "$part.page" $url
                    if ($LASTEXITCODE -eq 0 -and (Test-Path "$part.page")) {
                        $t = [IO.File]::ReadAllText("$part.page", $utf8)
                        # Une reponse valide est un JSON de FeatureCollection avec son total (une erreur du service est du XML).
                        if ($t.StartsWith('{"type":"FeatureCollection"') -and ($t -match '"totalFeatures":(\d+)')) { $texte = $t; break }
                    }
                    Start-Sleep -Seconds (3 * $essai)
                }
                if ($null -eq $texte) { $ok = $false; break }
                $attendu = [int]$Matches[1]
                $i0 = $texte.IndexOf('"features":[') + 12
                $i1 = $texte.IndexOf('],"totalFeatures"')
                if ($i0 -lt 12 -or $i1 -lt $i0) { $ok = $false; break }
                $corps = $texte.Substring($i0, $i1 - $i0)
                $retourne = if ($texte -match '"numberReturned":(\d+)') { [int]$Matches[1] } else { 0 }
                if ($retourne -gt 0) {
                    if (-not $premier) { $w.Write(',') }
                    $w.Write($corps)
                    $premier = $false
                }
                $nb += $retourne
                if ($retourne -eq 0) { break }
                $debut += $retourne
            }
            $w.Write(']}')
        }
        finally { $w.Dispose(); Remove-Item "$part.page" -ErrorAction SilentlyContinue }
        if (-not $ok -or $nb -ne $attendu) {
            Remove-Item $part -ErrorAction SilentlyContinue
            Write-Warning "Tuile ${ix}_${iy} : echec ($nb batiments sur $attendu ; relancer le script)."
            continue
        }
        Move-Item -Force $part $fichier
        $nouvelles++
        Write-Host ("[{0}/{1}] tuile {2}_{3} : {4} batiments, {5:N1} Mo" -f $fait, $total, $ix, $iy, $nb, ((Get-Item $fichier).Length / 1MB))
        Start-Sleep -Milliseconds 300
    }
}
$presentes = (Get-ChildItem $Dossier -Filter *.geojson).Count
Write-Host ("Termine : {0} tuiles dans {1} ({2} nouvelles sur {3} attendues). Source : IGN, BD TOPO, Licence Ouverte." -f $presentes, $Dossier, $nouvelles, $total)
