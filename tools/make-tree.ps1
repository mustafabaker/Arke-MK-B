$ErrorActionPreference = 'Stop'
Set-Location "$env:USERPROFILE\Documents\Default Project\Arke-src"
$files = git ls-tree -r --name-only HEAD
$build = @{}
foreach ($f in $files) {
    $parts = $f -split '/'
    for ($i = 1; $i -lt $parts.Count; $i++) {
        $dir = ($parts[0..($i - 1)] -join '/')
        if (-not $build.ContainsKey($dir)) { $build[$dir] = 0 }
        $build[$dir]++
    }
}
$lines = New-Object System.Collections.Generic.List[string]
$lines.Add('# GIT TREE — Arke MK-B')
$lines.Add('')
$lines.Add('## History (git log --graph)')
$lines.Add('```')
git log --graph --oneline --decorate -20 | ForEach-Object { $lines.Add($_) }
$lines.Add('```')
$lines.Add('')
$lines.Add("## Tracked tree (HEAD, $($files.Count) files)")
$lines.Add('```')
$shown = @{}
foreach ($f in ($files | Sort-Object)) {
    $parts = $f -split '/'
    $path = ''
    for ($i = 0; $i -lt $parts.Count - 1; $i++) {
        $path = if ($path) { $path + '/' + $parts[$i] } else { $parts[$i] }
        if (-not $shown.ContainsKey($path)) {
            $shown[$path] = $true
            $indent = '  ' * $i
            $count = $build[$path]
            $lines.Add($indent + $parts[$i] + '/  (' + $count + ' files)')
        }
    }
    $depth = $parts.Count - 1
    $lines.Add(('  ' * $depth) + $parts[-1])
}
$lines.Add('```')
[IO.File]::WriteAllLines("$env:USERPROFILE\Documents\Default Project\Arke-src\GIT_TREE.md", $lines, (New-Object System.Text.UTF8Encoding($false)))
"written: $((Get-Item GIT_TREE.md).Length) bytes, $($lines.Count) lines"
