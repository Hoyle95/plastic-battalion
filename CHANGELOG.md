# Changelog

What changed in each version of Plastic Battalion, newest first.

## 0.4.0-pre-alpha (2026-12-23)

### Added

- A new look for everything on the screen, like army equipment: riveted steel cases with worn olive paint, stencilled labels, and ammo boxes for the build buttons.
- Smooth lettering, at any size.
- Buttons light up under the mouse and sink when pressed.
- The building you choose shows its name and health.
- The size of the buttons and lettering follows the size of the window.
- Choose your own keys: press K, or click "change keys". Every action can have two keys, and you are warned when a key is used twice. A match against the computer waits while you do it.
- Your keys are kept in a plain text file, `keys.txt`, which you can edit or share.
- The buttons, hints and messages show the keys you chose.
- A main menu: Skirmish, Host a friend, Join a friend, Mods, Keys and Quit, with a battle going on behind it.
- Trucks have a hose. They suck up plastic with it, and squirt it out to put up buildings.
- Several trucks can work on one building, and more trucks finish it sooner. To send more, choose them and right click the building.
- A building that isn't finished can be cancelled, and the plastic used so far comes back.
- Trucks carry melted plastic in the back. It rises as they fill up and sinks as they empty.
- The piles of plastic are now separate toy bricks: walls, towers and stairs, with loose bricks around them. They go brick by brick, from the top, as trucks take them.
- Things keep their detail for longer when you zoom out.
- Broken soldiers, trucks and buildings melt into pools of plastic. Trucks suck the pools up, and get back less than the thing cost to make. They empty several small pools in one trip.
- Mods: change the look of the screen, or its whole layout, with your own files. Choose one from the menu, or make a new one there to start from. The game follows as soon as you save, and shows any mistake with its line. F4 brings back the built-in look.

### Changed

- To build, choose one or more trucks first. They fetch the plastic from your base, so a building is paid for bit by bit as it goes up, not all at once.
- Esc opens a menu during a battle, and no longer quits the game. A battle against the computer waits meanwhile.
- The screen is now drawn from a layout file and a style sheet, like a web page.
- The background blur is gone. F4 now brings back the built-in look. Everything in view is always sharp.
- The stats are laid out in columns and update four times a second, so they can be read.

## 0.3.0-pre-alpha (2026-12-23)

### Added

- Matches with bases: gather plastic, build, make soldiers and destroy every enemy building
- Trucks that collect plastic by themselves, from piles of toy bricks and from broken soldiers and buildings
- Four buildings: headquarters, barracks, depot and tower
- A computer opponent that builds a base and attacks in growing waves
- A flag where new soldiers gather, with a trail showing the way there
- A ring around the building you have chosen
- Buttons along the bottom and a small map you can click
- Matches with bases for two players

### Changed

- The game opens in a match with bases. F5 to F8 still start the big battles

### Fixed

- The green army started big battles with more soldiers than the tan army

## 0.2.0-pre-alpha (2026-12-23)

### Added

- Choosing soldiers and commanding them
- Shooting, and soldiers who break into pieces that stay on the table
- A tan army that comes looking for you
- Two players, connected directly

### Changed

- The background blur is off. F4 turns it on

## 0.1.0-pre-alpha (2026-12-22)

### Added

- Up to 5,000 plastic soldiers marching around a table
- A benchmark, stats and screenshots
