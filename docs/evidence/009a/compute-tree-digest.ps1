# Reproduce docs/spikes/009a-startup-model/baseline-manifest.json tree_digest.
# Run from the repository root. Paths are sorted ordinally; lines are joined
# with LF and no trailing LF. The two spike directories are excluded.

$paths = [System.Collections.Generic.List[string]]::new()
git ls-files --cached --others --exclude-standard | ForEach-Object {
  if (
    $_ -and
    -not $_.StartsWith("docs/spikes/009a-startup-model/") -and
    -not $_.StartsWith("tools/spikes/009a-startup-model/")
  ) {
    $paths.Add($_)
  }
}
$paths.Sort([StringComparer]::Ordinal)

$lines = foreach ($path in $paths) {
  $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToUpperInvariant()
  "$hash  $path"
}
$text = [string]::Join("`n", $lines)
$bytes = [System.Text.UTF8Encoding]::new($false).GetBytes($text)
$sha = [System.Security.Cryptography.SHA256]::Create()
$digest = ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString("X2") }) -join ""

Write-Output "file_count=$($paths.Count)"
Write-Output "tree_digest=$digest"
