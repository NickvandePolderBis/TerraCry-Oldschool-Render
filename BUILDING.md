# Building TerraCry

Build on the operating system you want to run the editor on. Each build produces
an optimized executable and copies the editable templates into a release folder.
Install a current stable Rust toolchain from https://rustup.rs/ first.

## macOS

Install the Xcode command line tools (`xcode-select --install`), open Terminal in
`landscape-studio`, and run:

```sh
./scripts/build-release.sh
```

The executable is `dist/<target>/terracry`. Run it from Terminal or open
it as an executable. This is a raw executable, not a signed `.app` bundle. macOS
may require approval for software built or downloaded outside the App Store.

## Linux

Install a C compiler and the platform's development packages for X11, Wayland,
OpenGL, and pkg-config. On Debian/Ubuntu, for example:

```sh
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
./scripts/build-release.sh
```

The executable is `dist/<target>/terracry`. A desktop session and working
XDG desktop portal are needed for native file dialogs. Package names and runtime
libraries can vary by distribution.

## Windows

Install Rust using rustup and the Visual Studio Build Tools with the **Desktop
development with C++** workload. In PowerShell, from `landscape-studio`:

```powershell
.\scripts\build-release.ps1
```

The executable is `dist/<target>/terracry.exe`. These are modern native
builds; compatibility with Windows XP is not provided or tested.

## Sharing and templates

Copy the entire `dist/<target>` folder when moving the application: `landscape/`
contains the scene templates and `materials/` contains the material templates.
Keep the `.template.png` gallery previews beside the matching `.template.terra`
documents; both build scripts include them.
The editor reads scene templates from beside the executable. The materials can
be loaded using **Load .mat**. Editing those copies affects that release folder.
Re-running the script replaces matching executable and template files in the
release folder, so keep customized copies elsewhere before rebuilding. Scene
files you save separately are unaffected.

## Other architectures and cross-compilation

The optional target argument selects an installed Rust target, for example
`./scripts/build-release.sh aarch64-apple-darwin` or
`.\scripts\build-release.ps1 -Target x86_64-pc-windows-msvc`. Install the
standard library with `rustup target add <target>`. Cross-compilation also
requires the destination platform's linker, SDK and any native libraries;
installing the Rust target alone does not provide these. Building natively on
each OS is the recommended route. Release binaries are not signed or packaged
as installers.
