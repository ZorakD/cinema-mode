$ErrorActionPreference = "Stop"
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$src = Join-Path $dir "CinemaMode.cs"
$out = Join-Path $dir "CinemaMode.exe"

Write-Host "Compilando CinemaMode.exe..."
& $csc /nologo /target:winexe /optimize+ /out:$out `
    /r:System.dll `
    /r:System.Core.dll `
    /r:System.Drawing.dll `
    /r:System.Windows.Forms.dll `
    /r:System.Web.Extensions.dll `
    $src

if ($LASTEXITCODE -ne 0) {
    throw "Error de compilación (código $LASTEXITCODE)"
}

Write-Host "Compilado correctamente: $out"
