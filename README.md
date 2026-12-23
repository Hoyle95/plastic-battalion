# Plastic Battalion

![Green plastic soldiers aiming across a wooden table, between toy blocks, books and a pencil](docs/header.jpg)

A real-time strategy game about plastic toy soldiers, fought across bedrooms, kitchens and back gardens.

Built from scratch for Windows and Linux, with its own engine.

> [!NOTE]
> This is a pre-alpha. Gather plastic, build a base, make soldiers and destroy every enemy building, against the computer or a friend on the same network. There are no tanks or sound yet.

## Trying it

Download the latest version from [Releases](https://github.com/Hoyle95/plastic-battalion/releases), unzip it and run `plastic-battalion.exe`. Windows only for now.

Windows may say it protected your PC, because the game isn't signed. Choose **More info**, then **Run anyway**.

You need a graphics card with Vulkan 1.3 and an up to date driver.

## Feedback wanted

The game is being tested on as many different computers as possible, so your results really help, good or bad.

1. **Run the benchmark:** press **F3** and wait about 25 seconds. It tries four army sizes and saves the results in `plastic-battalion-benchmark.txt`, next to the game.
2. **Show the stats:** press **F1** to show or hide your frame rate, graphics card and timings.
3. **Take a screenshot:** press **F12**. The picture is saved next to the game. Leave the stats showing if something looks wrong or runs slowly.

Then [open an issue](https://github.com/Hoyle95/plastic-battalion/issues) with the results, any screenshots, and what you saw. If the game doesn't start, say which graphics card you have and what the message said.

## Playing with a friend

You both need the same version of the game, on the same network.

1. One of you chooses **Host a friend** in the menu. The game shows an address. If Windows asks, let the game use private networks.
2. The other chooses **Join a friend**, types that address and presses Enter.

The host is the green army. To play over the internet, the host has to forward TCP port 24680 on their router, and the friend types the host's internet address.

Only play with people you trust: the game connects you directly, so you can see each other's address, and nothing you send is encrypted.

## What's new

See the [changelog](CHANGELOG.md).

## Building it

You need [Rust](https://rustup.rs) and a graphics card with Vulkan 1.3. On Windows you also need CMake and the Visual Studio C++ build tools. On Linux you need SDL3 installed.

    cargo run --release

## How to play

- Choose **Skirmish** in the menu to play against the computer
- Trucks collect plastic from the piles of toy bricks by themselves, and from the pools that broken soldiers melt into
- Trucks build too: they fill up with plastic at your base, then squirt it onto the building until it is finished. More trucks are quicker
- Build a barracks first, then make soldiers there. A depot near a pile makes the trucks' trip shorter. Towers guard your base
- The first attack comes after about three minutes
- You win when the enemy has no buildings left

## Controls

- Move: WASD or arrow keys
- Zoom: mouse wheel
- Turn and tilt: hold the middle mouse button and drag, or use Q and E to turn, R and F to tilt
- Choose soldiers: left click one, or drag a box around them. Hold Shift to add more, or Shift and click one to leave them out
- Choose every soldier of the same kind in view: double click one
- Choose the whole army: Ctrl and A
- Send them: right click. They keep marching, and shoot at what is in front of them
- Attack: right click an enemy, or hold Ctrl and right click the table. They stop to fight whoever they meet on the way
- Build: choose one or more trucks, click a button at the bottom or press Z, X, C or V, then click near your base. Hold Shift to place more than one
- Send more trucks to a building site: choose them, then right click it. Click the site and press G to cancel it and get the plastic back
- Make soldiers or trucks: click the building, then press T. G cancels one. Hold Shift for five
- Choose where new soldiers gather: click the barracks, then right click the table. A flag marks the place, and a trail shows the way
- Send trucks to a pile: choose them, then right click it. Right click your headquarters to let them choose for themselves
- Look somewhere else: click the small map
- New battle, once this one is over: Enter
- Stop: H
- Save a group: Ctrl and 1 to 9. Choose it again: 1 to 9
- Big battle without bases: F5 to F8 (500, 1,000, 2,500 or 5,000 soldiers). Enter goes back to a match with bases
- Change the keys: press K, or click "change keys" on the right. These are the keys the game starts with
- F1 stats, F2 vsync, F3 benchmark, F11 full screen, F12 screenshot, Home resets the view, F4 goes back to the built-in look, Esc opens the menu

Keys you change are saved in `keys.txt`, in `%APPDATA%\Plastic Battalion` on Windows and `~/.local/share/Plastic Battalion` on Linux. It is plain text, so you can edit it (then start the game again) or give it to a friend. Delete it to go back to the usual keys.

## Mods

A mod changes how the screen looks, how it is laid out, or both. In the menu, choose **Mods**, then **Make a new one**, then **Open the folder**. Each mod is a folder with:

- `mod.txt`: its name, who made it and what it does
- `screen.css`: your colours and style, put on top of the built-in ones
- `screen.html`: your own layout, if you want one. The built-in one is in the `examples` folder to start from

Save a file and the game follows straight away. Mistakes are shown with their line. To share a mod, give someone the folder. Mods can't change the battle, and can't run programs.

## Licence

Copyright (C) 2026 Hoyle95

**Code: [GNU GPL, version 3](LICENSE).** You can use it, change it, share it and sell it. If you release a changed version, you must share its code under the same licence. This covers everything in this repository except the art and sound below, and includes the shaders in `assets/shaders`. It comes with no warranty.

**Models, art and sound: [CC0](assets/LICENSE).** This covers everything in `assets` except `assets/shaders`. Use them for anything, such as renders, videos, 3D printing or your own game, and sell what you make if you like. The same goes for screenshots and videos of the game. No credit needed.

**The Plastic Battalion name, logo and branding are not included in either licence.** If you release your own version, it needs a different name and logo. See the [name and branding policy](BRANDING.md).

The licences of other software in the game are in [THIRD-PARTY.txt](THIRD-PARTY.txt).
