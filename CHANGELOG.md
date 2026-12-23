# Changelog

What changed in each version of Plastic Battalion, newest first.

## 0.4.0-pre-alpha (not released yet)

### Added

- A new look for everything on the screen, like army equipment: riveted steel cases with worn olive paint, stencilled labels, and ammo boxes for the build buttons.
- Smooth lettering, at any size.
- Buttons light up under the mouse and sink when pressed.
- The building you choose shows its name and health.
- The size of the buttons and lettering follows the size of the window.
- Choose your own keys: press K, or click "change keys". Every action can have two keys, and you are warned when a key is used twice. A match against the computer waits while you do it.
- Your keys are kept in a plain text file, `keys.txt`, which you can edit or share.
- The buttons, hints and messages show the keys you chose.

### Changed

- The screen is now drawn from a layout file and a style sheet, like a web page. This is the groundwork for making your own.
- The background blur is gone, and F4 with it. Everything in view is always sharp.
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
