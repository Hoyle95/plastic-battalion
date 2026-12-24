# Building and modding

[Back to the README](../README.md)

## Building the game

You need [Rust](https://rustup.rs) and a graphics card with Vulkan 1.3, plus:

- **Windows:** CMake and the Visual Studio C++ build tools
- **Linux:** SDL3

Then, in the game's folder:

    cargo run --release

## Running your own online service

The small program that introduces players to each other is here too. It needs one open UDP port, 24681, and keeps everything in memory only.

    cargo run --release -p meet -- --key service.key

The first start makes the key file. Keep that file private: anyone who has it can pretend to be your service. The program then prints a line starting `Key:`, which is the half you share. Without `--key` it makes a new key every time it starts.

Add `--port` for another port, or `--no-relay` so it only makes introductions. Everyone who wants to use it adds this line to `settings.txt`, in the same folder as `keys.txt`:

    server = your.address.example the-key-it-printed

The names it refuses are in `crates/meet/blocked-names.txt`.

## Making a mod

A mod changes how the screen looks, how it is laid out, or both. It can't change the battle or run programs.

1. In the menu, choose **Settings**, then **Make a new one**.
2. Choose **Open the mods folder** and edit the files.
3. Save, and the game follows straight away. Mistakes are shown with their line.

Each mod is a folder with:

| File | What it's for |
|---|---|
| `mod.txt` | Its name, who made it and what it does |
| `screen.css` | Your colours and style, on top of the built-in ones |
| `screen.html` | Your own layout, if you want one |
| PNG pictures | Icons, portraits, backgrounds or your own lettering, if you want them |

The `examples` folder has the built-in layout to start from, with ready-made parts in `extras.html` and `extras.css`.

If a mod goes wrong, press **F4** for the built-in look.

## Sharing a mod

Give someone the folder. They put it in their mods folder, then click it in **Settings**.
