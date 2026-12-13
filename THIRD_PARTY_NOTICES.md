# Third-party notices

This repository's top-level [MIT license](LICENSE) applies to original project code and documentation authored for this repository. It does not replace or relicense third-party libraries, tools, protocol references, firmware, device identifiers, names or trademarks.

## Protocol research references

The following projects are acknowledged as protocol and compatibility research references:

- **libratbag** — including the ASUS protocol reference in `src/asus.h`.
- **rog-mouse-control-center**.
- **rogdrv-web** — MIT-licensed upstream project.

Please consult each upstream project's repository for its current copyright and license terms. Their names and intellectual property remain with their respective owners.

## Rust dependencies

The application uses third-party Rust crates declared in the workspace manifests and `Cargo.lock`, including eframe, hidapi, tray-icon and winresource. Each crate remains subject to its own license and notices as distributed by its authors. For a current dependency/license inventory, inspect the resolved dependency metadata rather than treating this repository's MIT license as covering those crates.
