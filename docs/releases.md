# Releases — which one do I download?

Releases are published in [lastpool/wooL-releases](https://github.com/lastpool/wooL-releases/releases). Download the one marked **Latest**. The source of each release is in [lastpool/wooL](https://github.com/lastpool/wooL), under the same version number.

There is one build, for Windows x64. Windows 11 with an NVIDIA GeForce RTX card is the tested configuration. Windows 10, AMD and Intel cards, and Linux/Proton are untested, and there are no separate builds for them.

Version numbers are `MAJOR.MINOR.PATCH`: patch = fixes, minor = new features, major = breaking changes.

## Files in each release

| File | What it is |
|---|---|
| `wooL-X.Y.Z.zip` | The whole play folder, ready to run: `wool-launcher.exe`, `bin\wool.exe`, `bin\dlss\`, `bin\shader-replace\`, `bin\first-start\`, `controls.ini` and the license files |
| `wooL-X.Y.Z.zip.sha256` | The SHA-256 of the zip |

**No game files are included.** You supply your own copy of the game.

## Updating

The launcher checks for a newer release once, when it opens. When there is one, it offers it, and on your word it:

1. Downloads the zip and checks it against its `.sha256` file.
2. Waits until the launcher is closed and `wool.exe` is not running, then swaps the files.
3. Copies every file it replaces to `backup-<old version>` first. If anything goes wrong, those files are put back.

An update never writes or removes your own files: `controls.ini`, `launcher.json`, `game-dir.txt`, and the `cache\`, `logs\`, `reports\`, `mods\` and `data\` folders.

The launcher's **Versions** page takes the play folder back to a saved version, or forward again. The newest 3 saved versions are kept.

**Updating by hand:** extract the new zip to a new folder, then copy your own files and folders listed above from the old folder. Keeping `cache\` means the shaders are not prepared again.

## Shader cache

The pipeline cache is kept per graphics card, driver version and mode (`cache\pipelines\blobs-windows-v1-<card>-<driver>-<mode>`). After a driver update, wooL starts a new cache folder by itself, so there's no need to delete `cache\`.

To keep the pipeline cache on another drive, set `pipeline_cache_dir` in the game's `settings.ini` (in `data\<title id>\`), for example `pipeline_cache_dir = D:\wool cache\pipelines`.

## Verifying a download

The launcher checks the SHA-256 of every update by itself. To check a zip you downloaded yourself, in PowerShell:

```powershell
Get-FileHash -Algorithm SHA256 .\wooL-X.Y.Z.zip
```

Compare the result with the `.sha256` file of the same release.
