# Essai complet sur une machine jetable (GitHub Actions). Ne pas lancer sur son propre PC.
param([string]$Apps = 'tout')
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Reserve aux machines jetables de GitHub Actions.' }
$store = @{ rustcalc = 'Microsoft.WindowsCalculator'; rustsnap = 'Microsoft.ScreenSketch'; rustnote = 'Microsoft.WindowsNotepad'; rustalgia = 'Microsoft.Windows.Photos'; rustral = 'Microsoft.BingWeather'; rustalarme = 'Microsoft.WindowsAlarms' }
# Attend le programme seul : -Wait attendrait aussi RustSnap, qui reste ouvert en arriere-plan.
function Lancer([string]$file, [string]$arguments, [int]$seconds, $options = @{}) {
    $p = Start-Process $file $arguments -PassThru @options
    $null = $p.Handle
    $fini = $p.WaitForExit($seconds * 1000)
    if ($options.RedirectStandardOutput) { Get-Content $options.RedirectStandardOutput -Encoding UTF8 | Out-Host }
    if (-not $fini) {
        Get-CimInstance Win32_Process | Where-Object { $_.CreationDate -gt $debut } | Select-Object Name, ProcessId, ParentProcessId, CommandLine | Format-List | Out-Host
        throw "$file $arguments : pas fini apres $seconds s"
    }
    $p.ExitCode
}
function Rustine([string]$arguments) {
    Lancer $exe $arguments 300 @{ NoNewWindow = $true; RedirectStandardOutput = 'sortie.txt' }
}
$debut = Get-Date
$code = Lancer .\Rustine-Setup.exe '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' 120
if ($code) { throw "Installateur : code $code" }
$exe = "$env:LOCALAPPDATA\Programs\Rustine\rustine.exe"

$before = $store.Keys | Where-Object { Get-AppxPackage $store[$_] }
"Apps du Store presentes au depart : $($before -join ', ')"
# Ouvrir Rustine ne doit rien installer ni retirer.
$rust = { Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall | ForEach-Object PSChildName | Sort-Object }
$avant = & $rust
$ouverte = Start-Process $exe -PassThru
Start-Sleep 20
if ($ouverte.HasExited) { throw 'Rustine ne reste pas ouverte' }
$change = Compare-Object @($avant) @(& $rust)
if ($change) { throw "Ouvrir Rustine a change les apps installees : $($change.InputObject -join ', ')" }
foreach ($id in $before) { if (-not (Get-AppxPackage $store[$id])) { throw "Ouvrir Rustine a retire $($store[$id])" } }
if (Get-CimInstance Win32_Process -Filter "ParentProcessId=$($ouverte.Id)") { throw 'Ouvrir Rustine a lance un autre programme' }
Stop-Process -Id $ouverte.Id
'Ouvrir Rustine : rien installe, rien retire'
$indexation = (Get-Service WSearch -ErrorAction SilentlyContinue).StartType
if (Rustine "--remplacer $Apps --sans-paint") { throw 'Remplacement en echec' }

$done = if ($Apps -eq 'tout') { 'rustcalc', 'rustsnap', 'rustnote', 'rustyfiles', 'argus', 'rustalgia', 'rustral', 'rustalarme', 'rustfind', 'rustique' } else { $Apps -split ',' }
foreach ($id in $done | Where-Object { $_ -in $before }) {
    if (Get-AppxPackage $store[$id]) { throw "$($store[$id]) est encore installee" }
    "$($store[$id]) : retiree"
}
if ('rustalgia' -in $done -and (Get-AppxPackage Microsoft.ZuneMusic)) { throw 'Le Lecteur multimedia est encore installe' }
if ('rustral' -in $done) {
    if (Get-AppxPackage MicrosoftWindows.Client.WebExperience) { throw 'Les Widgets sont encore installes' }
    if (-not (Get-Process rustral -ErrorAction SilentlyContinue)) { throw 'Rustral ne tourne pas' }
    'Rustral : en route, Widgets et Meteo retires'
}
if ('rustalarme' -in $done) {
    if (-not (Get-Process rustalarme -ErrorAction SilentlyContinue)) { throw 'RustAlarme ne tourne pas' }
    $horloge = (Get-ItemProperty 'HKCU:\Software\Classes\ms-clock\shell\open\command').'(default)'
    if ($horloge -notmatch 'rustalarme.exe') { throw "ms-clock mene a $horloge" }
    'RustAlarme : en route, ms-clock branche'
}
if ('rustfind' -in $done) {
    if (-not (Get-Process rustfind -ErrorAction SilentlyContinue)) { throw 'RustFind ne tourne pas' }
    if ((Get-Service WSearch -ErrorAction SilentlyContinue).StartType -ne $indexation) { throw "L'indexation de Windows a change" }
    'RustFind : en route, indexation de Windows intacte'
}
# Ce que Windows ouvre vraiment, demande a l'API que l'Explorateur utilise.
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Assoc{[DllImport("shlwapi.dll",CharSet=CharSet.Unicode)]static extern int AssocQueryStringW(int f,int s,string a,string e,StringBuilder b,ref int n);public static string Get(string a,int k){int n=600;var b=new StringBuilder(n);return AssocQueryStringW(0,k,a,null,b,ref n)==0?b.ToString():"";}}'
$formats = @('.txt') + (Get-Item 'HKCU:\Software\Rustalgia\Capabilities\FileAssociations').Property
$refuses = @()
$reste = foreach ($ext in $formats) {
    $id = [Assoc]::Get($ext, 20)
    if ($id -notin 'RustNote.Document', 'Rustalgia.Media') {
        $choix = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\$ext\UserChoice" -ErrorAction SilentlyContinue).ProgId
        $classe = (Get-ItemProperty "HKCU:\Software\Classes\$ext" -ErrorAction SilentlyContinue).'(default)'
        # Admis : .webp, que les navigateurs ouvrent aussi, si Windows demande quelle app prendre.
        if ($ext -ne '.webp' -or $id -ne 'Unknown' -or $classe -ne 'Rustalgia.Media') { $refuses += $ext }
        "$ext : $id, app $([Assoc]::Get($ext, 4)) $([Assoc]::Get($ext, 21)), choix $choix, classe $classe"
    }
}
"Formats sans app par defaut Rust : $(@($reste).Count) sur $($formats.Count), dont refuses : $($refuses.Count) $($refuses -join ' ')"
$reste
# Windows Server n'a pas d'app du Store a retirer : ses vieilles apps gardent leurs formats.
$client = $before.Count -gt 0

$calc = (Get-ItemProperty 'HKCU:\Software\Classes\ms-calculator\shell\open\command').'(default)'
if ($calc -notmatch 'rustcalc.exe') { throw "ms-calculator mene a $calc" }
# calc.exe passe par ce protocole : la vraie preuve est la fenetre qui s'ouvre.
Start-Process 'ms-calculator:'
Start-Sleep 3
if (-not (Get-Process rustcalc -ErrorAction SilentlyContinue)) { throw "ms-calculator: n'ouvre pas RustCalc" }
'ms-calculator: ouvre RustCalc'
Get-Process rustcalc | Stop-Process

if ($client -and $refuses) { throw "Formats encore ouverts par une app Windows ou mal declares : $($refuses -join ' ')" }

if ($Apps -eq 'tout') {
    if (Rustine '--remplacer rustavox,rustyassistant') { throw 'Installation des apps en plus en echec' }
    'Rustavox et Rusty Assistant : installees'
}
if (Rustine '--retablir rustalgia') { throw 'Retablissement de Rustalgia en echec' }
foreach ($id in 'pngfile', 'jpegfile', 'WMP11.AssocFile.MP4') {
    if ($null -ne (Get-ItemProperty "HKCU:\Software\Classes\$id" -ErrorAction SilentlyContinue).NoOpenWith) { throw "$id est encore ecarte" }
}
if ($client) {
    foreach ($p in 'Microsoft.Windows.Photos', 'Microsoft.Paint') { if (-not (Get-AppxPackage $p)) { throw "$p n'est pas revenue" } }
    'Photos et Paint : revenues'
}
if (Rustine '--retablir rustcalc') { throw 'Retablissement en echec' }
# Windows peut recreer cette cle pour sa Calculatrice : seul un lien vers RustCalc est une erreur.
$cle = 'HKCU:\Software\Classes\ms-calculator'
if (Test-Path $cle) { 'ms-calculator apres retablissement :'; Get-Item $cle; Get-ChildItem $cle -Recurse }
$calc = (Get-ItemProperty "$cle\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
if ($calc) { throw "ms-calculator mene encore a $calc" }
if ('rustcalc' -in $before) {
    if (Get-AppxPackage $store.rustcalc) {
        'Calculatrice de Windows : revenue'
        Start-Process 'ms-calculator:'
        $fin = (Get-Date).AddSeconds(20)
        while (-not (Get-Process CalculatorApp, rustcalc -ErrorAction SilentlyContinue) -and (Get-Date) -lt $fin) { Start-Sleep 1 }
        if (Get-Process rustcalc -ErrorAction SilentlyContinue) { throw 'ms-calculator: ouvre encore RustCalc' }
        if (-not (Get-Process CalculatorApp -ErrorAction SilentlyContinue)) { throw "ms-calculator: n'ouvre pas la Calculatrice de Windows" }
        'ms-calculator: ouvre la Calculatrice de Windows'
    } else { 'Calculatrice de Windows : a reprendre dans le Store' }
}
'Essai reussi'
