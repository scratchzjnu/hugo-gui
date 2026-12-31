# ADR-0009: Media thumbnails via site-scoped asset protocol

Media thumbnails and the detail preview render real images through Tauri's `asset://` protocol, with the runtime asset-protocol scope limited to the root directories of registered sites (added when a site is loaded), never `$HOME/**` or a global wildcard.

## Considered Options

- **Site-scoped `asset://` (chosen)**: enable `app.security.assetProtocol`, call `app.asset_protocol_scope().allow(site_root)` for registered sites, and render `convertFileSrc(path)` in `ui/src/main.ts`. Zero new Rust dependencies, native lazy loading, satisfies both the CSP (`asset: http://asset.localhost`) and the path-containment rule in AGENTS.md.
- **Base64 data-URI command**: a Rust command returning a resized base64 image. Avoids asset-protocol scope entirely but adds `image`/`base64` dependencies and ships image bytes over IPC for every card. Kept as fallback if the Tauri scope API cannot be wired for the pinned version.
- **Broad `$HOME/**` scope**: simplest config, rejected because it grants read access to every file in the user's home directory, far beyond site roots.

## Consequences

Frontend image rendering must gate on `convertFileSrc` being available; a site removed from the registry should have its root removed from the scope where the API allows. Unreadable or unsupported files keep the extension placeholder.
