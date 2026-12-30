# Kardash (working title)

A top-down factory game with logic circuits, for browser and phone. An original
game with its own world, items, machines and look.

## Run it

You need Rust and Node. Use two terminals, both starting in this folder.

    cargo run -p server                       # the game server
    cd client && npm install && npm run dev   # the page, at http://localhost:5173

To try it on your phone over your own Wi-Fi, run `npm run dev -- --host` instead
and open the "Network" address it prints.

Tests: `cargo test`

## Two modes

- **Creative** (the focus for now): everything unlocked, endless storage, ground
  that never runs out. For checking that things work together.
- **Story**: gather by hand into storage tanks. Everything past that is still to come.

## Where things are

    game.json            items, buildings, recipes, costs, eras. Edit and restart
    worldgen/            makes the land from a seed. No dependencies
    game/                the rules of play, shared by the server and the preview
      src/factory.rs     belts, splitters, machines, logic, storage tanks
      src/world.rs       one world: building, pads, gathering, the tick, saving
      src/rules.rs       reads and checks game.json
      tests/play.rs      builds small factories and checks what comes out
    server/              connections (main.rs) and the database (db.rs, schema.sql)
    client/              Svelte page. It only draws what the server sends
      src/Map.svelte     camera, touch, drawing the map and blueprints
      src/kit.ts         the drawing kit: colours, solid parts, light and shadow
      src/things.ts      how machines, belts and gates look, built from the kit
      src/items.ts       how items look
      src/draw.ts        how the land looks
    preview/             the same game built into a page, for sharing without a server

## How it works

- **The server owns the world.** It runs 20 ticks a second. The page sends what the
  player wants to do and draws what comes back.
- **The land is never stored,** only its seed. Machines, pads, storage and dug-up
  ground are one JSON document per world, saved every 5 seconds, when you leave, and
  when the server stops. A crash can lose up to 5 seconds.
- **Belts move together, 4 times a second.** The server sends one byte per moving belt
  that's on your screen, and the page slides the items between tiles.
- **Every logic part takes exactly one tick.** That makes loops predictable, so players
  can build counters, memory and bigger circuits.
- **A wire into a machine or belt is its on/off switch.** With no wire it always runs.
  With several, it runs while any of them is on.

Speed: 19,200 parts take about 0.3 ms of each 50 ms tick
(`cargo test --release -p game -- --ignored --nocapture`).

## The look

"Painted steel": fully painted machines seen from straight above, lit from the top
left, on a flat, contoured island. There are no image files. Every machine is built from
solid parts in code, and a blueprint draws the same parts as ink lines on white paper.
Colours are at the top of `client/src/kit.ts`; ground colours are in `draw.ts`.

## Building rules

- Drills, smelters, assemblers and buffer tanks are 3 by 3 tiles. Ones built when they
  were 2 by 2 stay that size.
- Every machine has one way in and one way out, in the middle of opposite sides. A recipe
  with several ingredients needs a mixed belt.

- Machines need a concrete pad under all of them. Pads that touch count as one.
- Logistics and logic can go on a pad or straight on the ground.
- Drills go straight on a deposit (one tile is enough, more is faster) or anywhere on
  sand. Never on a pad, soil or bare rock.
- A pad can be resized by its edges, but not out from under a machine. Where a belt leaves
  a pad, a meter shows what goes by. Rates everywhere look back over the last 18 seconds.
- A highlighted group is pasted or moved whole, or not at all. A paste costs what building
  it would.
- **Wires** are for logic only. Machines and generators will use power lines.
- Pads can't cover water or ore. Trees are cleared automatically.
- Building takes its cost from storage; removing gives it all back.
- **The inventory tank** comes first, is free, and there's one per world. It stands for
  everything the player owns: three ways in, one way out. Its organizer sends out up to
  four items in set amounts, waiting for any that has run out so the mix stays right.
- **Buffer tanks** only hold items between machines. Storage inlets and outlets move items
  between a belt and what the player owns, from anywhere.

## Controls

| | Mouse and keys | Touch |
|---|---|---|
| Place | Left click | Tap a spot, then Place |
| Turn | Right click, or R (Shift+R back) | Tap the outline |
| Back to Pick | Escape | Pick |
| Groups | H, then drag a box. Ctrl+C, Ctrl+V, Delete | Highlight |
| Belts | Drag. Pull an end on, or back to erase | The same |
| Jump to | 1 to 7 categories, C belt, V wire, X erase, Q copy, B build, I storage, M map, WASD move | |

## Common changes

| To change | Edit |
|---|---|
| Items, recipes, costs, eras, storage tank size | `game.json` |
| Machine colours, outlines, shadows | `client/src/kit.ts` |
| Belt speed, buffer size | the top of `game/src/factory.rs` |
| How common, big or rich a resource is | `PATCHES` in `worldgen/src/lib.rs` |
| Sea level, rivers, deserts, mountains | `land()` in `worldgen/src/lib.rs` |
| Size and spacing of the islands | `isles()` in `worldgen/src/lib.rs` |

**Changing worldgen changes every existing world.** The test `map_has_not_changed`
warns you. If you mean it, update its number and raise `GENERATOR_VERSION`: older
worlds then open on the new land with their storage kept but their factories gone.

## Decided for later

- First milestone in Story: gather a set number of sticks and stones into bags or
  baskets, which unlocks the next tier. Then a full resource tree and tiers.
- Bridges and tunnels unlock the lands across the sea.
- Multiplayer: joining someone else's world by its code.

## Not built yet

- Pipes and pumps, so water and oil exist but nothing uses them. Power.
- Belts crossing over each other, undo, copy and paste, saved chips.
- Accounts. A player is a random id kept in the browser, so clearing site data
  loses access to your worlds.

## Putting it online

    cd client && npm run build && cd ..
    cargo build --release
    HOST=0.0.0.0 ./target/release/server      # serves the game and the page on port 3000

Put Caddy or similar in front for HTTPS. Settings: `HOST`, `PORT`, `GAME_DB`,
`GAME_RULES`, `GAME_SITE`.

## The fishing game that was here before

This repo used to hold Reel Chill, a multiplayer fishing game by Michael Deas and Nick.
Its last version is still in the history, at commit `819ba7a`:

    git checkout 819ba7a

Joining a friend's boat by code worked there, so look at `server/src/main.rs` and
`server/src/boat.rs` in that commit when co-op gets built.
