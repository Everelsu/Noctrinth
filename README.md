![Noctrinth](.github/assets/readme/banner.jpg)

# Noctrinth

**English** · [Русский](README.ru.md)

Noctrinth is a free, open-source Minecraft Java launcher based on the [Modrinth App](https://github.com/modrinth/code). Install mods from Modrinth and CurseForge, switch between Microsoft, Ely.by and offline accounts, and customize the launcher with plugins. No ads.

**[Download Noctrinth](https://noctrinth.com/#install)** · [Releases](https://github.com/Everelsu/Noctrinth/releases) · [Changelog](https://noctrinth.com/changelog/) · [Discord](https://discord.gg/jfsRQ2Qu9G) · [Issues](https://github.com/Everelsu/Noctrinth/issues)

![Noctrinth modpack browser with CurseForge selected](.github/assets/screenshots/curseforge-packs.jpg)

## Installation

Choose your platform on the [download page](https://noctrinth.com/#install). If you land on GitHub, expand **Assets** under the [latest stable release](https://github.com/Everelsu/Noctrinth/releases/latest).

| System | File | How to install |
| --- | --- | --- |
| Windows | `x64-setup.exe` or `arm64-setup.exe` | Check **Settings → System → About → System type**. Run the matching installer and follow the prompts. |
| macOS | `universal.dmg` | Open the disk image and drag Noctrinth to Applications. Works on Intel and Apple Silicon. |
| Debian / Ubuntu | `.deb` | Open the package in your software installer and choose **Install**. |
| Fedora | `.rpm` | Open the package in Software and choose **Install**. |
| Other Linux distributions | `.AppImage` | In the file properties, allow execution as a program and double-click the file. |

On Linux, run `uname -m` to check your CPU. Choose `amd64` or `x86_64` for x86-64, and `arm64` or `aarch64` for ARM64.

### First launch

1. Add your Microsoft or Ely.by account. For singleplayer and offline-mode servers you can also enter a nickname.
2. Select **Create instance → Import** to bring over instances from Modrinth App, Prism, MultiMC, ATLauncher, GDLauncher or CurseForge. To start fresh, open **Discover**, pick a modpack and select **Install**.
3. Open your library and press **Play**. If the game crashes, check **Logs** for a diagnosis.

Stable updates arrive through GitHub Releases. Install pre-releases manually.

## What the fork adds

| Switch catalogs in Discover | Search by installed mod |
| --- | --- |
| ![Switching from Modrinth to CurseForge in Noctrinth](.github/assets/readme/catalogs.gif) | ![Instance library](apps/app-frontend/src/changelog/screenshots/0.18.0_mainpage.png) |
| Import CurseForge profile codes or `.zip` packs, update mods and change versions. Translate descriptions with DeepL or Google Translate. | Try `@sodium` to find instances with Sodium, `#shader` to filter by type or `!outdated` to find updates. Open quick search with Ctrl+K or ⌘K. |

### Accounts and skins

Change Ely.by skins in the launcher or run two copies of an instance with different accounts. On offline servers, Noctrinth looks up skins by nickname on Ely.by, Mojang and LittleSkin.

![Saved Ely.by skins and the player preview](apps/app-frontend/src/changelog/screenshots/0.18.0_elybyskin.png)

### Plugins and settings

- Open **Settings → Plugins** to install [themes and extensions](https://noctrinth.com/plugins/), add content sources or try Quick CSS. Use **Ctrl+Shift+Alt+P** or launch with `--safe-mode` to disable plugins and styles.
- Change the accent, font and background, including GIF or video. Set a proxy for launcher requests.
- Choose a Java provider, configure a GPU per runtime on Windows or set up modern Java for Minecraft 1.7.10 and 1.12.2.

[Plugin documentation](https://noctrinth.com/docs/) · [Discussions](https://github.com/Everelsu/Noctrinth/discussions)

## Preview the website

Run `pnpm site:dev` from the repository root and open [localhost](http://127.0.0.1:4173/). Saving site templates or news rebuilds the preview and reloads the browser. Stop the server with Ctrl+C.

## Build from source

Requires [Node.js](https://nodejs.org/) ≥ 24.15, [pnpm](https://pnpm.io/), JDK 17, [Rust](https://www.rust-lang.org/tools/install), and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
pnpm install
```

For a fresh checkout, copy `packages/app-lib/.env.prod` to `packages/app-lib/.env`. Keep your existing file if you already have one. Set `SQLX_OFFLINE=true` if you have no local database, then start the app:

```bash
pnpm app:dev
```

Before opening a pull request, run the frontend checks:

```bash
pnpm prepr:frontend:app
```

## Repository layout

This is the upstream Modrinth monorepo, so it carries far more than the launcher — the website, the backend API and the shared libraries all live here. Noctrinth ships the desktop app.

| Path                                | What it is                                                       |
| ----------------------------------- | ---------------------------------------------------------------- |
| `apps/app`                          | Tauri shell — Rust commands, plugin host, window and updater     |
| `apps/app-frontend`                 | Desktop UI (Vue 3), plugin runtime, Noctrinth changelog & i18n   |
| `packages/app-lib`                  | Launcher core — accounts, instances, CurseForge, installs        |
| `packages/ui`                       | Shared Vue component library                                     |
| `apps/frontend`, `apps/labrinth`, … | Modrinth's website and backend, carried from upstream            |

For architecture and infrastructure that isn't fork-specific, the [upstream repository](https://github.com/modrinth/code) remains the reference.

## Relationship with upstream

Noctrinth syncs with [modrinth/code](https://github.com/modrinth/code) and pins its version to upstream's exactly: when Modrinth is on `0.23.5`, so is Noctrinth. Where both sides implement the same thing, upstream's version wins and the fork's is dropped. That is how the fork's shared `options.txt` profile, screenshots tab and download cache went: upstream's settings sync, Screenshots page and content store do the same jobs better.

A fix between upstream releases ships as a micropatch (`0.23.5+1`), which installs already on that version take as a normal update. Test builds ship as pre-releases (`0.23.6-beta.1`), which sort above the current stable and below the next one, so testers roll onto the real release the moment it lands.

## Publishing a release

1. Set the root `VERSION` and push the commit you want to build.
2. In GitHub Releases, choose **New release**, enter a tag such as `v0.24.1`, and choose **Save draft**. For a version such as `0.24.1-beta.1`, use the matching tag and check **Set as a pre-release**.
3. In **Actions → Noctrinth Release → Run workflow**, select the source branch (or the matching existing tag), choose `release`, and enter the draft's tag. The workflow publishes the draft once the five builds and updater manifest pass validation. Existing release notes are kept. The stable updater is published only for stable versions.

The selected ref is the source of the installers. If the release tag already points to a different commit, Actions shows a warning. GitHub's source archives still come from the tag.

Use `verify` to build all five targets without editing a release. To ship a micropatch, commit a positive build suffix in `VERSION` (for example `0.24.1+1`), then select `micropatch` and pass the existing stable tag `v0.24.1`. A micropatch stages the five builds before uploading new, build-numbered files. Existing download links keep working. If a job fails, use **Re-run failed jobs** on the same run and see **Summary** for the failed step.

## Contributing

Bug reports, plugins and pull requests are welcome — [open an issue](https://github.com/Everelsu/Noctrinth/issues) or read the [Plugin Docs](https://noctrinth.com/docs/) to start.

Found a bug that isn't Noctrinth-specific? It belongs [upstream](https://github.com/modrinth/code/issues); fixing it there means everyone gets it, and it reaches this fork on the next sync.

## License

The desktop app is licensed under [GPL-3.0](apps/app/LICENSE). Other packages carry their own licenses — see the `LICENSE` file in each, and [COPYING.md](COPYING.md) for details.

Modrinth branding is the property of Rinth, Inc. and is not used here; Noctrinth ships its own. Noctrinth is an independent fork and is not affiliated with or endorsed by Rinth, Inc.
