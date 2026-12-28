# Pushes main and all tags to both GitHub (origin) and Gitee (gitee).
# Usage:
#   ./scripts/push-all.ps1            # push main + tags
#   ./scripts/push-all.ps1 -DryRun    # only print what would be pushed
#
# Setup (once):
#   git remote add origin https://github.com/<you>/deskdock.git
#   git remote add gitee  https://gitee.com/<you>/deskdock.git
param(
    [switch]$DryRun,
    [string]$Branch = "main"
)

$ErrorActionPreference = "Stop"

function Get-RemoteUrl([string]$name) {
    $url = git remote get-url $name 2>$null
    if ($LASTEXITCODE -ne 0) { return $null }
    return $url
}

$remotes = @("origin", "gitee")
$available = @()
foreach ($r in $remotes) {
    $url = Get-RemoteUrl $r
    if ($url) {
        $available += $r
        Write-Host "[ok] $r -> $url"
    } else {
        Write-Host "[skip] remote '$r' is not configured"
    }
}

if ($available.Count -eq 0) {
    Write-Host "No remotes configured. Add them with: git remote add origin <github-url>; git remote add gitee <gitee-url>"
    exit 1
}

foreach ($r in $available) {
    if ($DryRun) {
        Write-Host "[dry-run] git push $r ${Branch}:refs/heads/${Branch}"
        Write-Host "[dry-run] git push $r --tags"
        continue
    }
    Write-Host "Pushing $Branch to $r ..."
    git push $r "${Branch}:refs/heads/${Branch}"
    if ($LASTEXITCODE -ne 0) { throw "push $Branch to $r failed" }
    Write-Host "Pushing tags to $r ..."
    git push $r --tags
    if ($LASTEXITCODE -ne 0) { Write-Host "[warn] pushing tags to $r failed (maybe no tags yet)" }
}
Write-Host "Done."
