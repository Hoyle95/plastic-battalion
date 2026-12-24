# Building and modding

[Back to the README](../README.md)

## Building the game

You need [Rust](https://rustup.rs) and a graphics card with Vulkan 1.3, plus:

- **Windows:** CMake and the Visual Studio C++ build tools
- **Linux:** SDL3

Then, in the game's folder:

    cargo run --release

## Running your own online service

The small program that introduces players to each other is here too. It needs one open UDP port, 24681, and keeps everything in memory only, unless you use `--state` below.

    cargo run --release -p meet -- --key service.key

The first start makes the key file. Keep that file private: anyone who has it can pretend to be your service. The program then prints a line starting `Key:`, which is the half you share. Without `--key` it makes a new key every time it starts.

Our own service only accepts the latest release, so a game you have changed needs your own service, or your own network. Yours accepts every version, unless you add `--newest` and a file with the one build to allow, such as `0.8.0-pre-alpha+1feab0`.

Add `--port` for another port, `--no-relay` so it only makes introductions, or `--state` and a file so battles carry on when you restart it. That file holds players' addresses and lobby passwords: keep it private and in memory, in `/run` for example. Everyone who wants to use it adds this line to `settings.txt`, in the same folder as `keys.txt`:

    server = your.address.example the-key-it-printed

The names it refuses are in `crates/meet/blocked-names.txt`.

## Making a mod

A mod changes how the screen looks, how it is laid out, or both. It can't change the battle or run programs.

1. In the menu, choose **Settings**, then **Make a new one**.
2. Choose **Open game folder**, go into `mods` and edit the files.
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
