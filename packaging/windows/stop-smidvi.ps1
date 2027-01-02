# Stop only programs belonging to this installation, including during updates.
param([Parameter(Mandatory=$true)][string]$InstallDir)
$ErrorActionPreference = 'Stop'
foreach ($name in 'smidvi-desktop', 'smidvi') {
    $expected = Join-Path $InstallDir "$name.exe"
    foreach ($process in Get-Process -Name $name -ErrorAction SilentlyContinue) {
        if ($process.Path -ne $expected) { continue }
        if ($name -eq 'smidvi-desktop') {
            $null = $process.CloseMainWindow()
        }
        if (!$process.WaitForExit(3000)) {
            $process.Kill()
            if (!$process.WaitForExit(5000)) { exit 1 }
        }
    }
}
exit 0
