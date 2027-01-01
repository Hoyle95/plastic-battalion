# Changelog

What changed in each version of Plastic Battalion, newest first.

## 0.11.0-pre-alpha (2027-01-01)

### Added

- **The battlefield is a real table in a real room.** It has legs and a frame, and stands on a rug in a playroom with a window, bookcase, sofa, toy shelves and lamps. The room is slightly out of focus, so the battle stays the sharpest thing on screen.

### Changed

- **Black smoke covers what you haven't explored.** You can't see anything under it, not even plastic, and the small map doesn't show it either. Send someone and it clears for good. Places you've explored but can't see now lie in deep shadow. Your whole team shares what it sees and what it has explored. Spectators always see everything.
- **A new battle behind the main menu.** Four armies fight a war that never ends, each from its own base in a corner of the table. Soldiers come out of barracks, tanks out of garages, trucks fetch plastic and rebuild what falls, while the camera slowly circles just above the table with the room behind it.
- **A clearer battle screen.** Buildings, units and orders each have their own box, heading and colour. Prices are blue, or red when you can't afford them.
- **See who you have selected.** Each kind of unit gets a tile with how many there are and their health. Point at a tile to see a health bar for every one of them, worst first. Click it to keep only that kind, or Shift+click to leave that kind out.
- **Wheels turn and tank tracks run** as vehicles drive, at the right speed. In a turn, each of a tank's tracks runs at its own speed.
- **Zoom out much further,** far enough to see the whole table.
- The camera stops at the walls of the room.

### Fixed

- Tanks and other vehicles no longer look torn and black from further away, and buildings no longer lose corners, pillars or roofs.
- Trucks are much quieter when they build and collect plastic, so shooting and explosions stand out.
- Fixed a fault in the network code that could make the game close without warning in an online battle.
- The game runs faster when the processor is what holds it back, most of all in battles with a lot of melted plastic.
- The chat box no longer covers the map list in the lobby.
- Two holes are gone from the depot: one in its pipe and one in the melted plastic.
- Mods with their own `screen.html` need the new battle screen from the `examples` folder: `commands` and `manage` are now `trains` and `orders`.

## 0.10.0-pre-alpha (2026-12-25)

### Added

- **Fog of war.** You only see what your army and your team can see. Nobody sees through books, mugs or buildings, so send someone round. Manned towers and helicopters look over them. Spectators see everything.
- **Armoured car:** fast, fires on the move, and good against soldiers and helicopters.
- **Repair truck:** welds your team's vehicles with its long arm, for a little plastic. It runs from enemies, but uses the arm on a soldier who comes too close, or on whatever you tell it to attack.
- **Medic:** heals hurt soldiers nearby, for free, but has no weapon.
- **Bunker:** put up to six riflemen inside to fire from cover. A sign above it shows how many are in, such as 2/6, and their rifles stick out when they shoot.
- **Turn a building before you place it** with R.
- **Aim a tower or bunker:** click it, then right click an enemy. The soldiers inside turn and shoot at that one while it is in range.
- **Send a medic or repair truck to one unit:** choose them, then right click whoever is hurt.
- **What you right click flashes** when your units are going to enter it, build it, repair it or heal it.
- **Helicopter:** flies over everything and hunts tanks. Bazookas, machine gunners, armoured cars and anti-air guns bring it down.
- **Wind-up bomb:** walks up to a building and goes off.
- **Radio man:** calls paratroops or a bombing run, and listens for enemies hidden in the fog.
- **Anti-air gun:** only shoots at things that fly.
- A third headquarters, which needs a garage first, and unlocks the last four.
- Rings show how far the units or buildings you choose can shoot (orange) and see (blue), and a tower, bunker or anti-air gun before you place it.
- A picture on every action button: each unit, building, upgrade and order.
- Five tunes for battles, in any order, with a short rest between them.
- **A toy dinosaur and a bucket in the middle of the table, to fight over.** Each holds twice as much plastic as a pile, and a truck carries three times its usual load from them. They sink into a puddle as they melt.
- Piles of bottle caps, buttons, dice, pegs and straws, as well as bricks.
- **Health bars above hurt units.** A bar goes a few seconds after the unit is back to full health.
- **Every soldier makes a different tower.** Each kind gets its own bonus in a tower, and its own weapon at level 3: a machine gun, twin machine gun, grenade launcher, rocket rack, long rifle, heavy mortar, radio mast or first aid post.
- **Every build and train button shows its plastic and its time,** cheapest first.

### Changed

- **A level 3 tower belongs to the soldier in it.** If they leave, it goes back to level 2 and you pay for the upgrade again. The game asks you first.
- **Buildings can stand side by side,** as long as they don't touch each other or anything on the table. A unit that gets shut in squeezes out.
- **Clearer strengths and weaknesses.** Snipers fire less often, machine gunners are easier to break, armoured cars do less to helicopters, bazookas are better against vehicles and worse against soldiers, and mortars and tanks do more to buildings.
- **Soldiers look after themselves better.** If someone out of reach shoots them, idle soldiers go after them, then come back. Mortars, snipers, medics and radio men step back from enemies who get too close. Units finish off weak enemies first, and snipers pick the most valuable soldier.
- Trucks stand closer to what they build or repair.
- Towers and bunkers no longer have a gathering flag, as they don't make anything.
- The hard computer trains what beats the units it has seen.
- **Battles take much less of the processor.** Working out routes and sight takes less than half the time.
- **The barracks can be upgraded.** A new one makes riflemen and grenadiers. Upgrade it for the rest.
- The soldier is now called the rifleman.
- **Ready means settled.** In a lobby, you can't change your colour or team while you are ready. If the host changes yours, only you have to press Ready again, not everyone.
- **Grenadiers are stronger.** They cost a little less, throw a little further and more often, and the blast is slightly wider and stronger.
- Riflemen do less damage to helicopters. Use bazookas, machine gunners, armoured cars or anti-air guns.
- The computer buys more trucks in a long battle.
- **The easy computer gives you a chance to learn.** It attacks later, in smaller groups, with a rest between, and goes home after a while. It never destroys your last two buildings, and leaves your base alone while your headquarters is badly damaged.
- **You can see a pile running out.** Each block slowly melts away, from the outside in, so the pile gets smaller instead of thinner.
- **The game opens faster,** most of all the first time, when the graphics driver has to prepare it.
- **Only one copy of the game opens at a time.** Opening it again brings the one you have to the front.
- **The table is bigger,** and armies on the same side of it start much further apart.
- The headquarters has two windows on each side, and the upgrade no longer covers them.
- The toy letter blocks say A, B and C, not B, P and A.
- There is a log for each time you start the game, in the `logs` folder, named with the date and time. The last 30 are kept, and they say much more about what went wrong. They still have no names, folders, chat or network addresses in them.

### Fixed

- A full truck could stop just short of the headquarters or a depot and wait there.
- Choosing Quit when a battle was over left you with no menu.
- A truck could push against a building next to the depot for ever. It now goes round to a side it can reach.
- Soldiers sent into a tower or bunker from behind could stop at its back wall. They now walk round to the ladder or door, and squeeze past parked trucks.
- Sandbags on towers and bunkers no longer float, boxes no longer stick out of the sandbags at the upgraded barracks, and round bricks have lost their dark streaks.

## 0.9.0-pre-alpha (2026-12-24)

### Added

- **Chat in battle.** Press **Enter** to type and **Tab** to switch between **Team** and **Global**. Spectators have a chat of their own.
- **When you lose but the battle goes on,** a sign in the middle of the screen lets you spectate or quit. A beaten army is out for good and can't build again.
- **When the battle ends,** a panel names the winner or the winning team, with everyone's colours below.
- Playing again after a battle is a button now, or **F5**. Enter opens the chat.
- Everyone's ping, beside their names in the lobby and in the pause menu. The pause menu has a **Players** panel that everyone can see, with each player's colour and an eye for spectators.
- The volume bar in Settings can be dragged.
- **Open game folder**, in Settings: your mods, screenshots, benchmark results and the log are there.
- A clear warning about who can see your IP address, before you host or join.
- The page at https://play.plasticbattalion.com shows if the online service is up, and has buttons to download the game and join our Discord.

### Changed

- Every online lobby is in the list, always. To keep one private, give it a password.
- Only the latest release can play online. Any other version is asked to download it. Playing on your own network still works with any version, as long as everyone has the same one.
- The main menu says **Play Offline**, **Join** and **Host**, with little icons.
- Join is simpler: click a lobby to join it, and lobbies with a password have a padlock, and the password box only appears when you pick one. The box for typing a name or network address is gone.
- Host: "My network only" is now **LAN**. A lobby stays online or LAN once it's made, and its title says which. To switch, make a new one.
- Choosing where everyone starts: click a place on the lobby's little map and pick a name from the list. The two swap places, or they move if it's empty.
- Every battle is on the table with four places, even with two armies, and any of them can be left empty. The lobby has a list to choose the map from, with one map so far. The number after its name is how many can play on it.
- Every place in the lobby is either Open or AI, and an AI's difficulty is a list. Open places can stay empty.
- Teams are a list: None, or Alfa to Zulu. Everyone starts on None, which means on their own.
- One **Move** button puts people into places, swaps them or makes them spectators. It replaces Play and Watch, with icons for each kind of move.
- The starting plastic and army size you choose are remembered for your next lobby: offline, LAN or online.
- A green tick by a player's name once they are ready. A new colour or team takes it away.
- The host can change anyone's colour and team. Everyone else only changes their own.
- Removing someone asks "Sure?" first. They can come back after 10 minutes, not never, and everyone sees who was booted by the host.
- New icons in the lobby: a person for players and an eye for people watching, with a server beside it for the host, who is always first in the list.
- The light in an online lobby is amber while it connects, green once it's online, and red if it failed or your game needs an update.
- The main sound button in Settings is now **Mute all**. It fades the other three switches, and they come back as you left them. It shows its shortcut key. The red "Muted" sign in the main menu is gone.
- The truck you start with is set to Build. New trucks still start on Collect.
- Keys are now called keybinds, and "Put them all back" is "Reset changes".
- Settings takes less room: the list of mods is only as tall as it needs to be.
- Much faster on computers without a gaming graphics card. On built-in graphics, big battles run nearly three times as fast as before on Low, twice as fast on Medium, and over one and a half times as fast on High. Gaming graphics cards gain about a fifth in big battles.
- Low and Medium use lighter models for soldiers sooner, and Low smooths edges less. Buildings, vehicles and bricks keep their detail.
- Screenshots save about four times faster.

### Fixed

- A lobby that closed could stay in the online list for half a minute if one message got lost.
- Joining a lobby could fail if someone was chatting at that moment.
- A lobby with a name like an internet address sent people who clicked it to that address instead.
- At most 8 people from one internet address can be in a lobby, so one person can't fill it.
- Oversized junk sent to a host on Windows could slow their lobby or battle to a crawl.
- Long names and long chat messages without spaces stay inside their boxes in the lobby.
- In the keybinds window, the longest list ran off the bottom. It scrolls now.
- Soldiers seen from further away had pale, broken shards around their legs and bases. They have new models for that distance.
- Zoomed in close, a click could pick a building behind the camera.
- If the graphics driver stops for a moment, the game starts its graphics again and your battle carries on, instead of closing. If it keeps happening, it switches to Low.
- A screenshot that couldn't be saved, on a full disk for example, closed the game. It now just says so.
- A mod with a very large, broken style file could freeze the game for most of a minute.
- One person flooding a lobby or a battle could get everyone else disconnected. The host's game now ignores the flood.
- A cheater could get an innocent player thrown out of a battle, slow the battle down for everyone with a flood of orders or messages, or block others from joining. None of that works now.
- If someone's game stops answering in a battle, the others wait 30 seconds at most, then carry on without them.
- In a very long battle, everyone could reach a point where no more soldiers, trucks or tanks could be made, and the plastic paid for them was lost.
- If your settings can't be saved, the game now says so.
- Pressing the benchmark key in a lobby closed the lobby. It now asks you to leave first.
- With two graphics cards, the game tries the other one if the better one can't run it.
- Error messages about the graphics are in plain words.
- The log leaves out any text quoted in a crash message, in case it was something you typed.
- On Linux, the log now says when the game was stopped by a fault in the graphics driver or the system.

## 0.8.0-pre-alpha (2026-12-24)

### Added

- Play with friends over the internet, with no account and nothing to change on your router. Choose Host a game, name your lobby, and friends pick it under Join a game.
- Join a game lists every online lobby: open ones first, then full ones, battles already under way, and lobbies on a different version, with the reason you can't join.
- See who's playing right now at https://play.plasticbattalion.com, updated live, and how many online battles have been finished today, in the last 7 and 30 days, and in total.
- Online play is encrypted: lobby passwords, names, chat and battles can't be read or changed on the way, not even by our own online service when it passes a battle along.
- If your game is too old to play online, or on a different version from your friend's, it now says so and gives you a button to get the newest one.
- A lobby can have a password. It still shows in the list, marked as needing one.
- A lobby holds up to 16 people. The map sets how many can play, four on the table, and everyone else watches. Everyone joins as a spectator, and the host gives them a place or swaps people around.
- The lobby lists everyone beside the chat. Players have a helmet and their army's colour, and spectators are white with an eye.
- Eight more army colours: red, orange, yellow, purple, pink, teal, brown and black. Click a colour in the lobby to choose from all twelve.
- Sliders for the starting plastic, from 0 to 10,000, and for the most units in an army, from 10 to 1,000. You can type a number too.
- The host can watch too, and you can watch computers fight each other in Play alone.
- Choose who starts where: click an army on the lobby's map, then its starting place.
- The host can remove people during a battle as well as in the lobby, and they can't come back to that lobby.
- Attack move: press Tab, or the new button, then right click where to go. Your soldiers head there and fight whoever they meet first.
- Settings has separate switches for the battle behind the menus, the sounds in the game, and the music. The volume and M still cover everything.
- Offensive names are blocked, for players and lobbies. If someone gets round it, everyone else sees "Player 2" instead.
- The main menu tells you when a newer version is out, in the top right corner. Click it to open the download page.
- A Linux version.
- An installer for Windows. It adds the game to the Start menu, and running a newer one updates it and keeps your settings.
- The game and its installer have an icon.
- All your barracks share one queue and train at the same time, and so do your garages. If one is damaged, the others take over what it had waiting.
- Double click a building to choose every one of that kind in view, then right click once to set where they all gather.
- Choose trucks and right click a building that is damaged, unfinished or waiting: they see to that one first, then go back to the job they had.

### Changed

- Nobody shoots while walking. Soldiers and tanks stop to fire, then carry on to where you sent them.
- Soldiers step around friends who have stopped to shoot, so more of a crowd gets to fire.
- The depot is a vat of melted plastic. It fills as your stock grows, and trucks pour into it and drink from it.
- Soldiers, trucks and tanks take about a quarter longer to make.
- The battle behind the menus never ends. Mixed groups of soldiers and tanks keep charging in from both sides, and it no longer starts again when one side wins.
- Every army starts with just its headquarters and one truck.
- The ready-made battle types are gone. Set each place to a computer, Open or Empty, and pick the teams yourself.
- Computers build fewer towers and trucks when armies are small, so they still have soldiers to attack with, and send bigger attacks when armies are large.
- The main menu has Play alone, Host a game and Join a game, and there is a page for setting up a lobby.
- The game now checks that everyone has exactly the same rules, not just the same version number. The code after the version on the main menu shows yours.
- If someone's game stops matching the others, it now says whose.
- Right click an enemy and your soldiers go for that one. They pass closer enemies, follow if it moves, and stop when it is gone.
- The truck's hose is one bending pipe, and you can see lumps of plastic travel along it.
- Everything you send is now repeated until it arrives, so a poor connection causes fewer and shorter pauses.
- Battles on your network now use UDP port 24680 only. If you forwarded the TCP port on your router, you no longer need to.

### Fixed

- Trucks no longer repair a building while soldiers shoot at it from just outside the old limit.
- If you were knocked out of a battle with friends while others fought on, pressing Enter threw you into a new battle against computers. If you were the host, it ended the battle for everyone.
- Moving or resizing the window, or just holding its title bar, froze the game. In a battle with friends everyone had to wait, and you could be dropped. The game now carries on.
- The stats box (F3) covered the main menu.
- Trucks parked inside each other at a pile of plastic. Each one now takes its own space around it.
- The machine gunner's helmet had stubs that looked like spikes.
- The grenadier's free hand is a clenched fist, not a limp open hand.
- The garage's walls looked dented and streaky. All the buildings have cleaner, flatter walls now.
- In a short window, the lobby ran off the screen and Start couldn't be reached. Menus now shrink to fit.
- If you were minimised when a battle ended and the host started another, you got stuck or were thrown out of it. Your game now follows along.
- If you watched your battle, left the lobby and made another, your place could be mixed up.
- After you were knocked out, the game could say your friend was still fighting when only computers were left.
- A new building was never started if your only truck on Build had been told to stop. Another truck now takes the job.
- Choosing a saved group left a building selected as well.
- Garages looked crumpled from further away.
- The bottom of a soldier's neck stuck out of the back of the collar when they looked down.
- Grenadiers held the grenade back to front before a throw.
- Soldiers from two armies heading for the same spot could swap places in each other's plans.

## 0.7.0-pre-alpha (2026-12-23)

### Added

- A proper lobby for friends on the same network: up to four players, with computers in any other places. Everyone types a name and picks their own colour and team, there is a chat, and the battle starts when everyone is ready.
- Battles on your network show up by themselves under Join a friend. You can still type an address.
- Melt down a building you no longer want, finished or not: click it, then Melt down (Delete). It stays marked, and trucks on Build burn it into a pool worth half of what was put in, then trucks collect the pool. Press it again to stop, and they repair it. You can't melt your last building.
- Buildings show their damage: scorched at first, then broken corners and smoke, then a burning wreck. They go up in a big explosion when they are destroyed.
- Trucks on Build repair damaged buildings, before they build anything new. A full repair costs half the building's price. They wait while enemy soldiers are close. A wrench floats over each of your buildings that needs repair.
- A damaged building makes nothing until it is fully repaired, and neither does one marked to melt down. Click it and a red message says why, and what it is waiting for. A headquarters can still make one truck if you have none left.
- Queue up soldiers, trucks and tanks while the building is still going up. They start when it is finished.
- Trucks can fight with their burner. By themselves they only go for a soldier or two close by, and drive home from anything else: tanks, crowds, or shots from far away. Right click an enemy with trucks to attack anything, buildings too.
- Towers have three levels, and need a soldier inside to shoot. Choose a soldier and right click the tower to send them up. Click the tower to upgrade it, or to make the soldier leave (Space).
  - **Level 1**, 80 plastic: a bare platform. The soldier has no cover, and the tower can only be damaged once it is empty.
  - **Level 2**, 100 more: a roof and sandbags. The soldier is safe inside, and keeps fighting until the whole tower falls.
  - **Level 3**, 150 more, once your headquarters is upgraded: armour and a mounted machine gun, deadly against soldiers.
- Every kind of soldier fights their own way from a tower, and reaches further: grenadiers throw grenades, snipers snipe, mortars fire mortars. At level 3 they use the mounted gun instead.
- After a battle, everyone goes back to the lobby together for another.
- If a friend leaves in the middle of a battle, a computer takes over their army and the battle goes on.
- Pause a battle with friends: ask with the button on the screen, in the Esc menu or with the Pause key. It stops once more than half of you agree, and anyone can end it.
- A log for when something goes wrong: `plastic-battalion-log.txt`, next to the game. It shows what the game was doing and which graphics card and driver you have, and nothing personal. Send it to us if the game crashes.

### Changed

- The Cancel button on an unfinished building is gone: use Melt down instead. If nothing has been put into it yet, it just goes.
- The flag that shows where new soldiers gather only appears while its building is selected.
- Towers are new models, with the real soldier standing in them, and cost 80 plastic instead of 120. The computer has to send soldiers up and pay for upgrades too.
- All seven soldiers are new models, with proper faces, hands, uniforms and kit. They hold their weapons properly, with a finger at the trigger.
- The tank, the truck with its hoses and burner, every building, the flag, grenades, rockets, shells and broken bits are new models too.
- Computers bring mortars when your towers with roofs hold them off.
- Soldiers move their arms, heads and weapons. They lower their weapons when no enemy is near, look around and stretch while they wait, and raise their weapons when a fight is close. The wobbly walk stays.
- Grenadiers throw their grenade properly, and only hold it up in a fight. Mortar crews drop their bomb down the tube and cover their ears.
- Toy bricks look hard and shiny, with sharp edges.
- Trucks have a switch: Collect or Build. They start on Collect. Trucks on Build work through what you have placed, and collect when there is nothing to build. If you place something and no truck is on Build, the nearest one switches over.
- When you run out of plastic, trucks on Build fetch some themselves and put it straight into the building, without taking it home first.
- Trucks only use the burner on solid things. They just suck pools up.
- Everything that breaks leaves half the plastic it cost, up from about a third.
- Pools of melted plastic only join when they almost touch, and stray bits melt where they fall instead of sliding across the table.
- Soldiers stop and shoot when they meet an enemy on their way, instead of running into them. Send them away and they still run.
- Soldiers look ahead and step around each other, and swap places instead of pushing when they line up.
- Smoother edges on everything when Shadows is set to High.
- The small extra shadows where things touch the table are gone: they flickered, and the main shadows now do that job.
- It is easy to see when the sound is off: the Mute buttons for sound and music stay pressed in, red and marked Muted, and the menu shows one too until you turn the sound on.

### Fixed

- Trucks no longer seem to collect from nothing. At a pile that is nearly gone they work on the last bricks, not the empty middle, and they wait for a new pool to appear before they suck it up.
- Pools of plastic no longer vanish from view in very big battles.
- Far less flicker: shadows no longer crawl or jump when you zoom, and the dotted, cross-hatched pattern on soldiers and their stands is gone.
- Bright edges sparkle less when the camera moves.
- Mods that list buildings show the right health for upgraded ones.
- Loose bricks no longer end up inside books, blocks and pencils that lie at an angle.
- A mod with a very narrow text box or a gigantic scrolling panel no longer crashes the game.
- You can keep building in a very long battle: buildings that were gone still counted towards the limit.
- A battle paused by the Esc menu stays paused when you minimise the game, and the truck hoses go quiet.
- The benchmark results are always saved next to the game, as it says.

## 0.6.0-pre-alpha (2026-12-23)

### Added

- Set up a battle before you play: an easy, normal or hard computer or a friend, how much plastic you both start with, and the most units an army can have.
- Up to four armies in a battle: one against one, two against two, or everyone for themselves. Choose who plays, which team they are on and your own colour: green, tan, grey or blue.
- A new table with a corner for each of the four armies.
- Your team fights on if you lose your base, and you win or lose together.
- Music in the menus, with its own switch in Settings.
- Easy and hard computers. Hard is quicker and builds better. No computer cheats: they all pay the same prices, wait the same times and give the same orders as you.
- A Benchmark page in the menu, with the results on the screen and a button to copy them. Big battles with up to 5,000 soldiers are there too.
- Start again, in the Esc menu.
- Softer, deeper shading in corners and small, sharp shadows where things touch the table. Thank you to LordOdin for the first contribution to the game.
- Shadows can be set to Low, Medium or High in Settings, for slower computers.
- Lost bricks lie scattered around the table. Soldiers and vehicles push them aside.

### Changed

- Hosting and joining have their own screens in the menu. You can paste an address, and copy yours.
- F5 to F10 do nothing now. What they did is in the menu.
- Smooth, soft shadow edges without grain or dots, and no more dark blotches on bricks and buildings.
- Book pages no longer shimmer, book edges no longer glow, and the barracks roof has a cleaner edge.
- Playing with a friend: orders arrive quicker on a home network, slower connections get the time they need, and far less is sent. The game tells you when it is waiting for your friend, and ends the battle if their game stops answering.
- Putting up a building in a big battle takes less than half the work it did.
- Toy bricks now have true proportions and are all the same scale.
- The computer defends its base with as many soldiers as it needs, helps its team, brings bazookas against tanks and no longer waits forever to attack.
- Trucks collect equally fast for every army. Some armies used to get slower trucks.
- Soldiers without orders stay where they are. Before, a new building could send them walking into an enemy base.
- Both players in a two-player battle need this version.

## 0.5.0-pre-alpha (2026-12-23)

### Added

- Grenadiers. They lob grenades that hurt every enemy near the blast, and are best against crowds. 50 plastic at the barracks, and you start with two.
- Bazooka soldiers. Their rockets are best against tanks, trucks and buildings, and poor against soldiers. 60 plastic at the barracks, once your headquarters is upgraded.
- Upgrade your headquarters for 400 plastic. It gets a new floor and more health, and opens the garage, the bazooka and the soldiers below.
- Garages and tanks. A garage costs 300 plastic and a tank 220. Tanks turn their turrets, fire shells and run over enemy soldiers. Bazookas stop them.
- Machine gunners (50 plastic), snipers (60) and mortars (90). They stand still to fire. Snipers only hurt soldiers, and mortars can't hit anything close.
- Every weapon is now good against some things and poor against others: soldiers, vehicles or buildings.
- Trucks have a burner that folds out of the bonnet. It melts the plastic as the hose sucks it up, then folds away.
- Tell a truck what comes first: click it, then Collect (N) or Build (L). Click again to let it choose for itself.
- A Settings screen, in the main menu and the Esc menu: choose how the screen looks from the mods you have, open the mods folder, set the volume and change the keys.
- Alt and Z hides everything on the screen, for a clear view or a clean screenshot. Press it again, or Esc, to bring it back. Alt can be used in your own keys too.
- Mods can use their own pictures and lettering, boxes to type in, scrolling lists, and drawings on the screen or on the table. Ready-made parts to copy are in the `examples` folder.
- Explosions, with cotton wool smoke. They throw soldiers and loose pieces about, and scatter bits of plastic.
- Chips fly when a bullet hits. Trucks and buildings burst apart with far more force.
- Sound: shots, explosions, breaking and clattering plastic, slurping and squirting hoses, buttons, and a bugle when you win or lose. It gets quieter with distance and comes from the side it happens on.
- Set the volume in Settings, or with - and =. M turns the sound off and on.
- A barracks can have different soldiers waiting in line. T makes a soldier, Y a grenadier, U a bazooka, I a machine gunner, O a sniper and P a mortar. You can change these keys.

### Changed

- The build buttons are always there. Place buildings without choosing a truck, and trucks come and build them, in the order you placed them. With nothing to build, they collect plastic.
- New keys: F1 shows all the keys, F2 takes a screenshot and F3 shows the stats. Vsync is now Ctrl and F2, and the benchmark Ctrl and F3. Keys you chose yourself stay as they are.
- Screenshots go in a `screenshots` folder next to the game, named by date and time.
- Settings takes the place of Mods and Keys in the menus.
- Mods with their own `screen.html` need the new `builds` list for the build buttons. The built-in layout in the `examples` folder shows how.
- The computer uses grenadiers from the first minute, and upgrades its headquarters for tanks and the new soldiers.
- Big battles have a few of the new soldiers in each army.
- Both players in a two-player battle need this version.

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
