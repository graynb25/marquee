# Community Sample

An unsigned community package for Marquee's QuickJS extension host. It is the
sideload example: install `extensions/community-sample.mqx` from Sources >
Extensions, review the permission sheet and consent before it runs.

It exposes three capabilities:

- `catalog`: `catalog.list` and `catalog.search`
- `metadata`: `metadata.get`
- `stream`: `stream.resolve`

The two items are:

| Item | Year | Source | License |
|---|---|---|---|
| Sintel trailer | 2010 | W3C media examples | CC BY 3.0 |
| Flower | 0 | MDN Web Docs | CC0 1.0 |

Ids are strings. Both stream URLs are HTTPS and covered by
`permissions.mediaOrigins`. The manifest sets `permissions.network` to false
because the sample never fetches a page or an API.

Trust is `community`, never `verified`. The Extensions page shows an Unsigned
badge. The host checks the declared capability, validates every catalog row and
the resolved stream URL, and rejects a stream outside the media origin
allowlist. Code runs in the QuickJS sandbox without a filesystem, process,
environment or ambient network.

To rebuild the archive, zip the flat files at the package root:

```powershell
$dir = "extensions/community-sample"
$out = "extensions/community-sample.mqx"
Remove-Item $out -ErrorAction SilentlyContinue
Add-Type -AssemblyName System.IO.Compression
$zip = [System.IO.Compression.ZipFile]::Open($out, "Create")
foreach ($name in "manifest.json", "index.js", "icon.svg", "README.md") {
  [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
    $zip, (Join-Path $dir $name), $name, [System.IO.Compression.CompressionLevel]::Optimal)
}
$zip.Dispose()
```

`extensions/community-sample.mqx` is committed so the page can point at a real
file. The Rust test `community_sample_archive_is_valid` parses the committed
archive.
