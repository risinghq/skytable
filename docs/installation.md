# Installation

skytable builds from source with the Rust toolchain that
[mise](https://mise.jdx.dev) installs from [mise.toml](../mise.toml):

```sh
mise install
cargo build --release -p skytable
```

The app is then `target/release/skytable`.

## Linux

The build needs these system libraries (Debian and Ubuntu names):

```sh
sudo apt-get install libfontconfig-dev libfreetype-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev
```

The dialogs that open and export a file need an XDG desktop portal, such as
`xdg-desktop-portal-gtk`. Without one, a file still opens from the command line.

The window draws with Vulkan. On a machine without a GPU driver, Mesa's software
renderer works:

```sh
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json target/release/skytable
```
