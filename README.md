# Plastic Battalion

![Green plastic soldiers aiming across a wooden table, between toy blocks, books and a pencil](docs/header.jpg)

A real-time strategy game about plastic toy soldiers, fought across bedrooms, kitchens and back gardens.

Built from scratch for Windows and Linux, with its own engine.

> [!NOTE]
> This is a pre-alpha. Gather plastic, build a base, make soldiers and destroy every enemy building, against the computer or up to three friends on the same network.

## Trying it

Download the latest version from [Releases](https://github.com/Hoyle95/plastic-battalion/releases), unzip it and run `plastic-battalion.exe`. Windows only for now.

Windows may say it protected your PC, because the game isn't signed. Choose **More info**, then **Run anyway**.

You need a graphics card with Vulkan 1.3 and an up to date driver.

## Feedback wanted

The game is being tested on as many different computers as possible, so your results really help, good or bad.

1. **Run the benchmark:** choose **Benchmark** in the menu, then **Run it**, and wait about 25 seconds. It tries four army sizes, shows the results and saves them in `plastic-battalion-benchmark.txt`, next to the game.
2. **Show the stats:** press **F3** to show or hide your frame rate, graphics card and timings.
3. **Take a screenshot:** press **F2**. The picture goes in the `screenshots` folder, next to the game. Leave the stats showing if something looks wrong or runs slowly.

Then [open an issue](https://github.com/Hoyle95/plastic-battalion/issues) with the results, any screenshots, and what you saw. If the game doesn't start, say which graphics card you have and what the message said.

## Playing with friends

Up to four of you can play, on the same network and with the same version of the game.

1. One of you chooses **Play**, then **Friend** in each place a friend will take. If Windows asks, let the game use private networks.
2. The others choose **Join a friend** and pick the battle from the list. If it isn't there, type the address the host sees.
3. Everyone picks a colour and a team, then presses **Ready**. The host starts the battle.

The host chooses the starting plastic and the size of the armies, and can fill other places with computers. If a friend leaves during a battle, a computer takes over their army. To play over the internet, the host has to forward TCP port 24680 on their router, and friends type the host's internet address.

Only play with people you trust: the game connects you directly, so you can see each other's address, and nothing you send is encrypted.

## What's new

See the [changelog](CHANGELOG.md).

## Building it

You need [Rust](https://rustup.rs) and a graphics card with Vulkan 1.3. On Windows you also need CMake and the Visual Studio C++ build tools. On Linux you need SDL3 installed.

    cargo run --release

## How to play

- Choose **Play** in the menu, then one against one, two against two or everyone for themselves, with easy, normal or hard computers, how much plastic you both start with, and how big the armies can get. The computer plays by the same rules as you, at every level
- Trucks collect plastic from the piles of toy bricks by themselves, and from the pools that broken soldiers melt into
- Trucks build too, once they are set to Build: they fill up with plastic at your base, then squirt it onto the building until it is finished. If you have run out, they fetch some and use it straight away. Several buildings are built in the order you placed them. If no truck is set to Build when you place something, the nearest one switches over
- Build a barracks first, then make soldiers there. Grenadiers are best against crowds
- Upgrade your headquarters to open the garage, for tanks, and four more soldiers. Bazookas stop tanks, machine gunners and snipers stop soldiers, and mortars reach furthest
- A depot near a pile makes the trucks' trip shorter. Towers guard your base
- The first attack comes after about three minutes, or six on easy
- You win when the enemy has no buildings left

## Controls

- Move: WASD or arrow keys
- Zoom: mouse wheel
- Turn and tilt: hold the middle mouse button and drag, or use Q and E to turn, R and F to tilt
- Choose soldiers: left click one, or drag a box around them. Hold Shift to add more, or Shift and click one to leave them out
- Choose every soldier of the same kind in view: double click one
- Choose the whole army: Ctrl and A
- Send them: right click. They stop to shoot at enemy soldiers and vehicles in their way. Send them away from the enemy and they keep running
- Attack: right click an enemy, or hold Ctrl and right click the table. They stop to fight whoever they meet on the way
- Build: click a button at the bottom or press Z, X, C, V or B, then click near your base. Hold Shift to place more than one
- Upgrade: click your headquarters, then press J
- Switch what a truck does: click it, then press N to collect or L to build. Trucks start on Collect. Trucks on Build collect when there is nothing to build
- Send trucks to a building site yourself: choose them, then right click it. Click the site and press G to cancel it and get the plastic back
- Melt down a building of yours: click it, then press Delete, or choose trucks, hold Ctrl and right click it. It becomes a pool worth half its price, and trucks collect it. Your last building can't be melted
- Trucks run from danger by themselves, but burn a soldier who comes close. To attack with them, choose them and right click an enemy or an enemy building
- Make soldiers, trucks or tanks: click the building, then press T. At a barracks, Y makes a grenadier, U a bazooka, I a machine gunner, O a sniper and P a mortar. G cancels one. Hold Shift for five
- Choose where new soldiers gather: click the barracks, then right click the table. A flag marks the place, and a trail shows the way
- Send trucks to a pile: choose them, then right click it. Right click your headquarters to send them home with what they carry
- Look somewhere else: click the small map
- Play again, once the battle is over: Enter
- Stop: H
- Save a group: Ctrl and 1 to 9. Choose it again: 1 to 9
- Big battles without bases, with up to 5,000 soldiers, are on the Benchmark page of the menu
- If the game runs slowly, turn Shadows down in Settings
- Sound: - and = change the volume, and M turns it off or on. It is in Settings too
- Change the keys: press K, or click "Change keys" on the right or in Settings. These are the keys the game starts with
- Hide everything on the screen, for a clear view: Alt and Z. Press it again, or Esc, to bring it back
- F1 all the keys, F2 screenshot, F3 stats, F11 full screen, Ctrl and F2 vsync, Ctrl and F3 benchmark (from the menu), Home resets the view, F4 goes back to the built-in look, Esc opens the menu, Pause asks your friends for a pause

Keys you change are saved in `keys.txt`, in `%APPDATA%\Plastic Battalion` on Windows and `~/.local/share/Plastic Battalion` on Linux. It is plain text, so you can edit it (then start the game again) or give it to a friend. Delete it to go back to the usual keys.

## Mods

A mod changes how the screen looks, how it is laid out, or both. In the menu, choose **Settings**, then **Make a new one**, then **Open the mods folder**. To use a mod someone gave you, put its folder in there and click it in Settings. Each mod is a folder with:

- `mod.txt`: its name, who made it and what it does
- `screen.css`: your colours and style, put on top of the built-in ones
- `screen.html`: your own layout, if you want one. The built-in one is in the `examples` folder to start from, with ready-made parts in `extras.html` and `extras.css`
- PNG pictures, if you want them, for icons, portraits, backgrounds or your own lettering

Save a file and the game follows straight away. Mistakes are shown with their line. To share a mod, give someone the folder. Mods can't change the battle, and can't run programs.

## Licence

Copyright (C) 2026 Hoyle95

**Code: [GNU GPL, version 3](LICENSE).** You can use it, change it, share it and sell it. If you release a changed version, you must share its code under the same licence. This covers everything in this repository except the art and sound below, and includes the shaders in `assets/shaders`. It comes with no warranty.

**Models, art and sound: [CC0](assets/LICENSE).** This covers everything in `assets` except `assets/shaders`. Use them for anything, such as renders, videos, 3D printing or your own game, and sell what you make if you like. The same goes for screenshots and videos of the game. No credit needed.

**The Plastic Battalion name, logo and branding are not included in either licence.** If you release your own version, it needs a different name and logo. See the [name and branding policy](BRANDING.md).

The licences of other software in the game are in [THIRD-PARTY.txt](THIRD-PARTY.txt).
