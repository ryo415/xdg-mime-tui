# xdg-mime-tui

Rust TUI for inspecting and changing `xdg-mime` associations.

## Run

```sh
cargo run
```

## Features

- Query and set the default application for a MIME type.
- Detect a MIME type from a file path with `xdg-mime query filetype`.
- Search installed `.desktop` files from XDG application directories.
- Select an existing MIME type from `mimeapps.list`.
- Add an application to a MIME type's user `Added Associations`.
- Install and uninstall existing Shared MIME-info XML files with user mode:
  - `xdg-mime install --mode user <xml>`
  - `xdg-mime uninstall --mode user <xml>`

## Keys

- `Tab` / `Shift+Tab`: switch tabs
- `j` / `k` or arrow keys: move through application list
- `/`: edit application search
- `s`: open existing MIME type picker
- `m`: edit MIME type
- `f`: edit file path
- `y`: detect MIME type from file path
- `a`: edit manual desktop ID
- `d`: query current default application
- `+`: add the selected or manually entered application to the current MIME type
- `Enter`: set the selected/manually entered application as default
- `p`: edit MIME XML path in the MIME XML tab
- `i`: install MIME XML in user mode
- `u`: uninstall MIME XML in user mode
- `r`: reload `.desktop` files
- `Esc`: cancel text input, or quit when not editing
- `q`: quit

In the MIME type picker:

- type to filter existing MIME types
- `Up` / `Down`: move through MIME types
- `Enter`: set the selected MIME type into the MIME type field
- `Esc`: close the picker
