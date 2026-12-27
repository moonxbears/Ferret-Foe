# Frizzy Foe — 150-Wearable Master Catalog (Pack 4 Expansion)

Authoritative reference for **Frizzy Foe's 150-Wearable Catalog**, expanding the live 100-item catalog (`#1–#100`, documented in [`docs/wearables-100-catalog.md`](wearables-100-catalog.md)) with **50 fundamentally new, mechanically distinct Pack 4 wearables (`#101–#150`, catalog indices `100..150`)**.

Every wearable fits cleanly into Frizzy Foe's **5-slot Wardrobe architecture** (`Head`, `Face`, `Back`, `Paws`, `Hand`) backed by the zero-allocation 192-bit `GearMask([u64; 3])` and compiled into `GEAR_CATALOG` across [`rust/src/player/gear/catalog.rs`](../rust/src/player/gear/catalog.rs), [`rust/src/player/gear/catalog_pack3.rs`](../rust/src/player/gear/catalog_pack3.rs), and [`rust/src/player/gear/catalog_pack4.rs`](../rust/src/player/gear/catalog_pack4.rs).

---

## Full 150-Wearable Slot Summary (Exact 30 Per Slot)

| Slot | Base + Pack 1 (`#1–#30`) | Pack 2 (`#31–#50`) | Pack 3 (`#51–#100`) | Pack 4 (`#101–#150`) | **Total** |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Head** | 8 | 2 | 10 | 10 (`100..110`) | **30** |
| **Face** | 5 | 5 | 10 | 10 (`110..120`) | **30** |
| **Back** | 7 | 3 | 10 | 10 (`120..130`) | **30** |
| **Paws** | 4 | 6 | 10 | 10 (`130..140`) | **30** |
| **Hand** | 6 | 4 | 10 | 10 (`140..150`) | **30** |
| **Total** | **30** | **20** | **50** | **50** | **150** |

---

## Pack 4 — Head (`#101–#110`, indices `100..110`)

| # | Idx | Variant | Display Name | Active `[V]` Ability | Passive |
| :---: | :---: | :--- | :--- | :--- | :--- |
| #101 | `100` | `PinballBumperCrown` | **Pinball Bumper Crown** | **Arcade Bumper Drop** (3.4 s CD) — Drops 3 glowing arcade pinball bumpers (up to 6 live, 14 s) that hyper-ricochet targets bumper-to-bumper with ascending synth dings. | +25% Chaos Score, Bouncy Ragdoll |
| #102 | `101` | `StormcloudBeanie` | **Stormcloud Umbrella Hat** | **Mini Thunderhead Patrol** (6.0 s CD, 5.5 s) — Summons an autonomous roaming mini thunderhead drifting ahead pouring rain and zapping jagged 3D lightning bolts downward. | +25% Dook Radius, +20% Swim Speed |
| #103 | `102` | `DominoTopHat` | **Grand Domino Top Hat** | **Kinetic Domino Cascade** (5.2 s CD) — Deploys 8 giant 2 m glossy dominoes in a curving line and tips #1 for a sequential kinetic chain ending in a golden mega-domino blast. | +30% Prop Push, +20% Chaos Score |
| #104 | `103` | `JugglerJesterCap` | **Gravity Juggler Jester** | **Figure-8 Orbit Spike** (5.5 s CD, 4.5 s) — Scoops up to 3 nearby props/NPCs into a live figure-8 parabolic juggling orbit overhead; re-tap `[V]` or finish spikes the top object forward like a volleyball ace. | +20% Jump Velocity, +20% Chaos Score |
| #105 | `104` | `CuckooClockHelm` | **Cuckoo Clock Belfry** | **Five-Beat Cuckoo Punch** (5.8 s CD, 5.0 s) — Plants a wooden chalet cuckoo tower punching a spring-loaded golden cuckoo 5 m forward on every 1.0 s beat (5 beats) ending in a brass gong blast. | +25% Attack Impulse, +20% Dook Radius |
| #106 | `105` | `MoleMinerHelmet` | **Subterranean Mole Helmet** | **Turf-Geyser Burrow** (5.5 s CD, 3.5 s) — Burrows underground as a fast steerable raised dirt-mound fin immune to bumps, then erupts upward beneath crowds in a turf geyser. | 1.20x Move Speed, +25% Prop Push |
| #107 | `106` | `OrbitalDishBeanie` | **Orbit-Strike Dish Beanie** | **Orbital Ion Sky-Strike** (6.8 s CD, 1.6 s lock) — Paints a shrinking cross-hair target beacon 10 m ahead luring curious NPCs, then drops a towering 35 m orbital ion sky-laser column. | +30% Chaos Score, +20% Dook Radius |
| #108 | `107` | `PuppeteerBeret` | **Mirror-Mime Marionette Cap** | **Marionette Mirror Strings** (6.5 s CD, 6.5 s) — Strings up to 4 nearby NPCs with glowing puppet cords so they mirror your live jumps, sprints, spins, and flops in real time. | +20% Jump Velocity, +25% Chaos Score |
| #109 | `108` | `ChopperBeanie` | **Twin-Blade Chopper Beanie** | **VTOL Downwash Hover** (6.2 s CD, 4.5 s) — Sustained VTOL helicopter hover-flight rising up to 7 m with full air steering while projecting a circular ground rotor-downwash ring below. | 0.78x Gravity, +25% Jump Velocity |
| #110 | `109` | `VolcanoTikiCrown` | **Mini Volcano Tiki Crown** | **Magma Mortar Barrage** (5.5 s CD) — Lobs 6 glowing molten magma mortar boulders in high parabolic arcs that land as sizzling hot-foot lava puddles making NPCs hop wildly. | +25% Attack Impulse, +20% Chaos Score |

---

## Pack 4 — Face (`#111–#120`, indices `110..120`)

| # | Idx | Variant | Display Name | Active `[V]` Ability | Passive |
| :---: | :---: | :--- | :--- | :--- | :--- |
| #111 | `110` | `KaleidoscopeGoggles` | **Saturn-Ring Kaleidoscope** | **Counter-Spin Saturn Rings** (6.2 s CD, 4.2 s) — Locks props/NPCs into two counter-rotating tilted Saturn planetary rings (inner 3.5 m CW, outer 7.0 m CCW) before opposite tangential slingshot. | +25% Dook Radius, +20% Chaos Score |
| #112 | `111` | `XRayBlueprintSpecs` | **X-Ray Blueprint Specs** | **Ribcage Scan & Loot Pop** (4.8 s CD, 0.65 s) — Cyan-emerald scan wedge shocks NPCs into ribcage-jolt leaps and materializes 4 hidden bonus treasure props popping out of the ground. | +30% Chaos Score, +20% Dook Radius |
| #113 | `112` | `AuctioneerMonocle` | **Auctioneer Bidding Specs** | **LOT #1 Bidding Scrum** (5.8 s CD, 4.0 s) — Crowns the nearest prop as glowing LOT #1; nearby NPCs sprint into a frantic central bidding scrum until a giant gavel slams SOLD! blasting the pile. | +35% Chaos Score, +20% Prop Push |
| #114 | `113` | `PeriscopeVisor` | **Submarine Periscope Mask** | **Clockwork Homing Torpedo** (4.4 s CD) — Fires a terrain-and-water-skimming homing clockwork torpedo leaving a foamy wake that curves into the nearest vehicle or crowd up to 28 m before a towering waterspout. | 1.70x Swim Speed, +20% Attack Impulse |
| #115 | `114` | `Cinema3DGlasses` | **Retro 3D Anaglyph Glasses** | **Anaglyph Echo Snap** (5.4 s CD, 3.5 s) — Splits nearby targets into offset red & cyan ghost echoes that violently snap back together pinching and sky-popping every target. | +20% Chaos Score, +25% Dook Radius |
| #116 | `115` | `ArcWelderMask` | **Plasma Arc-Welder Mask** | **Sculpture Cluster Weld** (5.6 s CD, 9.0 s) — Welds up to 5 nearby props into a single rigid glowing sculpture cluster so smacking one piece spins the whole sprawling contraption. | +30% Prop Push, +25% Attack Impulse |
| #117 | `116` | `OperaSniperGlasses` | **Zoom-Snipe Opera Glasses** | **500kg Anvil Air-Mail** (4.2 s CD) — 45 m extreme precision telescopic sightline dropping a whistling 500 kg cartoon iron anvil directly onto the distant targeted NPC, prop, or car. | +30% Attack Impulse, +20% Chaos Score |
| #118 | `117` | `SudsFoamBeard` | **Suds-Foam Firehose Beard** | **Expanding Foam Hills** (4.6 s CD) — Sprays 6 expanding puffy translucent soap-foam domes (0.4 m -> 1.8 m mounds for 10 s) forming bouncy slippery foam hills that buoy NPCs and cushion jumps. | Bouncy Ragdoll, +30% Swim Speed |
| #119 | `118` | `HypnoParadeSpecs` | **Pied-Piper Hypno-Swirl** | **Breadcrumb Marching Band** (6.5 s CD, 8.0 s) — Mesmerizes up to 6 NPCs into a high-stepping marching band actively following your historical breadcrumb footpath until a star-burst dismissal. | +15% Move Speed, +30% Dook Radius |
| #120 | `119` | `ThermalLockNvgs` | **Thermal Recon Lock NVGs** | **6-Target Micro-Dart Ripple** (4.5 s CD, 0.85 s) — Scans a 24 m cone painting neon-green lock-on diamonds on up to 6 distinct targets, then ripples 6 curving homing micro-darts in rapid 0.08 s bursts. | +15% Move Speed, +25% Attack Impulse |

---

## Pack 4 — Back (`#121–#130`, indices `120..130`)

| # | Idx | Variant | Display Name | Active `[V]` Ability | Passive |
| :---: | :---: | :--- | :--- | :--- | :--- |
| #121 | `120` | `SeesawPlankPack` | **Acrobat Seesaw Launcher** | **Fulcrum Catapult Seesaw** (4.2 s CD) — Deploys a 5 m fulcrum seesaw (up to 2 live, 12 s): objects on Side A rocket 22 m skyward whenever you or heavy clutter slam Side B. | +25% Jump Velocity, +25% Prop Push |
| #122 | `121` | `ConveyorBeltPack` | **Factory Conveyor Dispenser** | **Motorized Treadmill Strip** (4.4 s CD) — Unrolls a 9 m x 2.4 m motorized chevron treadmill strip (up to 2 live, 14 s) whisking everything on it forward at 16 m/s. | +20% Move Speed, +25% Prop Push |
| #123 | `122` | `ChromeToasterPack` | **Pop-Up Chrome Toaster Pack** | **Double-Toast Pop-Launch** (3.8 s CD, 0.75 s heat) — Heats for 0.75 s then *DING!* launches TWO giant 1.6 m spinning buttered-toast frisbees forward while popping you straight skyward. | +30% Jump Velocity, +20% Attack Impulse |
| #124 | `123` | `StuntKitePack` | **Turbo Stunt-Kite Parasail** | **Figure-8 Parasail Swoop** (5.8 s CD, 6.0 s) — Launches a tethered diamond stunt-kite 8 m overhead carving figure-8 wind swoops that pull you in surf-leaps while its glowing tail clotheslines crowds. | Hold `[Space]` to Glide, 0.82x Gravity |
| #125 | `124` | `ZiplineSpoolPack` | **Dual-Post Zipline Spool** | **Dual-Post Zipline Cable** (4.0 s CD) — Tap 1 anchors Post A, tap 2 anchors Post B (up to 35 m away) spanning a rideable glowing steel zipline cable for 20 s zipping ferrets/NPCs/props across at 22 m/s. | +20% Move Speed, +15% Jump Velocity |
| #126 | `125` | `PaintballSentryPack` | **Auto-Aim Paintball Sentry** | **Rainbow Paintball Turret** (4.8 s CD) — Drops an autonomous swiveling tripod paintball turret (up to 2 live, 12 s) tracking nearest targets within 16 m and firing splattering rainbow paintballs. | +25% Chaos Score, +20% Attack Impulse |
| #127 | `126` | `StuntRampPack` | **Fold-Out Stunt Ramp Pack** | **Deployable Booster Ramp** (3.4 s CD) — Unfolds a sturdy 6 m striped curved booster stunt ramp / gap bridge (up to 3 live, 18 s) launching sprinting ferrets, bikes, and rolling props onto rooftops. | +20% Move Speed, +25% Jump Velocity |
| #128 | `127` | `BouncyCastlePack` | **Bouncy-Castle Launch Pad** | **Compounding Castle Pad** (4.8 s CD) — Inflates a 5 m x 5 m colorful castle trampoline floor (14 s) where every prop, NPC, and ferret landing rebounds 1.25x higher every bounce. | Bouncy Ragdoll, +30% Jump Velocity |
| #129 | `128` | `HotPotatoBombPack` | **Disco Dodgeball Hot-Potato** | **Pass-The-Bomb Panic** (5.4 s CD, 4.5 s fuse) — Sticks a beeping smiley-bomb onto an NPC who panics and sprints to pass it to the nearest neighbor (each pass boosts blast!) until exploding in rainbow confetti. | +30% Chaos Score, +20% Dook Radius |
| #130 | `129` | `RailCannonPack` | **Orbital Rail-Cannon Coil** | **Supersonic Vacuum Tunnel** (4.6 s CD, 0.60 s) — Fires an instant 36 m piercing supersonic railgun slug; 0.25 s later the hollow vacuum tunnel violently implodes inward sucking clutter and NPCs into the corridor. | +30% Attack Impulse, +20% Prop Push |

---

## Pack 4 — Paws (`#131–#140`, indices `130..140`)

| # | Idx | Variant | Display Name | Active `[V]` Ability | Passive |
| :---: | :---: | :--- | :--- | :--- | :--- |
| #131 | `130` | `IceRinkBlades` | **Figure-8 Ice-Rink Blades** | **Figure-8 Ice Tile Trail** (5.2 s CD, 5.0 s) — Paints a dynamic trail of 10 persistent glistening cyan ice tiles (12 s) as you carve loops so crossing NPCs and props spin-glide out of control. | 1.45x Move Speed, +15% Prop Push |
| #132 | `131` | `SuctionOctoPaws` | **Pinball Suction Plungers** | **5-Bounce Chain Ricochet** (4.5 s CD, 3.5 s) — Launches a kinetic chain-dash that auto-ricochets 1.25x faster off up to 5 walls, props, and NPCs with echoing suction pops. | 1.20x Move Speed, Bouncy Ragdoll |
| #133 | `132` | `QuicksandSandals` | **Desert Quicksand Sandals** | **Quicksand Vortex Burp** (5.6 s CD, 7.0 s) — Stamps a 6 m swirling golden quicksand vortex that spirals NPCs and props inward sinking them waist-deep before burping everyone skyward in a sand-fountain. | +25% Prop Push, +20% Dook Radius |
| #134 | `133` | `VelcroStackSocks` | **Super-Velcro Stacker Socks** | **6-Story Jenga Topple** (6.0 s CD, 7.0 s) — Magnetically stacks up to 6 nearby props vertically into a swaying 6-story Jenga tower beside you; re-tap `[V]` or finish kicks the base toppling it forward. | +30% Prop Push, +20% Chaos Score |
| #135 | `134` | `MeteorCraterBoots` | **Meteor Crater-Maker Boots** | **Comet Hover Dive-Bomb** (5.8 s CD, 1.1 s hover) — Rockets 16 m straight up into a steerable targeting hover with a glowing molten ground reticle, then dive-bombs like a blazing comet with a fiery crater shockwave. | +35% Jump Velocity, +25% Attack Impulse |
| #136 | `135` | `TapDanceOxfords` | **Rhythm Tap-Dance Oxfords** | **4-Beat Tap Sequencer** (4.8 s CD, 2.4 s) — 4-beat step-sequencer emitting synchronized left/right/forward shock-lines on beats 1–3 (making crowds hop in rhythm) before a beat-4 jazz-hands gold burst. | +20% Move Speed, +25% Dook Radius |
| #137 | `136` | `CoasterLoopSkates` | **Loop-de-Loop Track Skates** | **360° Coaster Loop Launch** (5.4 s CD, 2.0 s ride) — Summons a 7 m vertical glowing neon roller-coaster loop-the-loop (12 s) and rockets you smoothly around the full 360° upside-down loop flinging exit speed to 26 m/s. | 1.50x Move Speed, +20% Jump Velocity |
| #138 | `137` | `CircusStiltPaws` | **Telescoping Circus Stilts** | **2.2m Telescoping Stride** (6.2 s CD, 6.0 s) — Extends 2.2 m telescoping red-gold circus stilts lifting you above crowds and cars with giant sweeping strides. | 1.25x Move Speed, +30% Jump Velocity |
| #139 | `138` | `PinballFlipperShoes` | **Twin Pinball-Flipper Shoes** | **Twin Arcade Flippers** (4.8 s CD) — Plants TWO giant 3.5 m glowing arcade pinball flipper paddles (8 s) that automatically snap forward with huge angular whip whenever props or NPCs roll between them. | +30% Attack Impulse, +25% Prop Push |
| #140 | `139` | `BubbleElevatorBoots` | **Hydro-Tube Bubble Elevator** | **12m Glassy Bubble Column** (5.0 s CD) — Erupts a shimmering 12 m-tall vertical ascending glassy water-bubble column (10 s) lifting ferrets, props, and NPCs smoothly to rooftop height. | 1.55x Swim Speed, 0.85x Gravity |

---

## Pack 4 — Hand (`#141–#150`, indices `140..150`)

| # | Idx | Variant | Display Name | Active `[V]` Ability | Passive |
| :---: | :---: | :--- | :--- | :--- | :--- |
| #141 | `140` | `AnglerFishingRod` | **Pro Angler Cast-n-Reel** | **Cast-n-Reel Bobber Hook** (4.2 s CD, 3.5 s) — Tap 1 casts a ballistic red-white bobber 24 m hooking the nearest NPC/prop; tap 2 (or auto-reel) furiously reels them bouncing & tumbling straight to your paws. | +30% Swim Speed, +20% Attack Impulse |
| #142 | `141` | `WreckingBallCrane` | **Wrecking-Ball Pendulum** | **7m Pendulum Gantry** (6.4 s CD, 7.0 s) — Summons an overhead 7 m crane gantry with a giant 1.5 m wrecking ball swinging in a wide 60 Hz harmonic pendulum across 10 m smashing everything in its arc. | 1.45x Attack Impulse, +35% Prop Push |
| #143 | `142` | `CometYoYo` | **Pro-Spinner Comet Yo-Yo** | **Sleeper Sweep & Snap-Back** (3.8 s CD, 2.2 s) — Throws a glowing neon yo-yo 11 m out on a luminous string sleeping spinning (sweeping crowds as you strafe) before snapping violently back dragging hooked props. | +25% Attack Impulse, +15% Move Speed |
| #144 | `143` | `AlpineCheeseWheel` | **Alpine Cheese-Wheel Roll** | **Cooper's Hill Cheese Chase** (5.0 s CD) — Launches a giant 1.8 m golden Swiss cheese wheel rolling downhill along terrain slopes for 10 s while nearby NPCs dive head-over-heels chasing it. | +25% Chaos Score, +25% Prop Push |
| #145 | `144` | `BoxingGloveTrap` | **Spring Boxing-Glove Trap** | **Accordion Haymaker Trap** (3.6 s CD) — Plants up to 3 disguised red proximity ambush traps (15 s) firing a giant leather boxing glove 5 m out on a telescoping accordion with a *POW!* haymaker. | 1.40x Attack Impulse, +20% Chaos Score |
| #146 | `145` | `MaestroBaton` | **Maestro Symphony Baton** | **Symphony Staff Crescendo** (6.2 s CD, 5.0 s) — Levitates up to 10 props/NPCs to musical-staff heights oscillating in a rhythmic sine-wave symphony before a *CRESCENDO!* slam converges them onto your target. | +30% Dook Radius, +25% Chaos Score |
| #147 | `146` | `PartyDroneRemote` | **Party-Drone Buddy Remote** | **Quad-Rotor Confetti Buddy** (6.8 s CD, 12.0 s) — Launches an autonomous hovering quad-rotor party drone orbiting your shoulder that auto-darts out every 1.2 s to spotlight-flash & confetti-pop nearby targets. | +25% Chaos Score, +15% Move Speed |
| #148 | `147` | `CartoonPaintRoller` | **Bounce-Paint Road Roller** | **Bounce-Paint Road Strip** (4.4 s CD) — Paints an 8 m x 2.5 m glowing magenta cartoon bounce-paint road strip (up to 2 live, 14 s) turning stepping props/NPCs into hyper-springy rubber balls and boosting ferrets. | 1.20x Move Speed, Bouncy Ragdoll |
| #149 | `148` | `TitanSlingshot` | **Titan Y-Slingshot Launcher** | **Titan Pouch Sky-Twang** (4.6 s CD, 0.7 s load) — Snaps a giant wooden Y-slingshot onto the ground, loads the nearest live prop/NPC into its elastic pouch, and *TWANG!* launches them 35 m across the sky. | +30% Attack Impulse, +30% Prop Push |
| #150 | `149` | `ChaosSnowglobe` | **Pocket Island Snowglobe** | **Blizzard Snowglobe Shake** (6.5 s CD, 5.5 s) — Encloses a 13 m glittering glass snowglobe dome around you, shaking everything inside with alternating blizzard updrafts and cross-winds before a crystal chime pop. | +30% Chaos Score, 0.86x Gravity |

---

## Signature Pack 4 Five-Slot Sandbox Combos

1. **The Arcade Pinball Machine**: `Pinball Bumper Crown` (Head) + `Saturn-Ring Kaleidoscope` (Face) + `Factory Conveyor Dispenser` (Back) + `Twin Pinball-Flipper Shoes` (Paws) + `Bounce-Paint Road Roller` (Hand) — Roll crowds down a 16 m/s conveyor onto bounce-paint straight into twin auto-snap flippers surrounded by 6 hyper-ricochet bumpers.
2. **The Rooftop Express**: `Twin-Blade Chopper Beanie` (Head) + `Zoom-Snipe Opera Glasses` (Face) + `Dual-Post Zipline Spool` (Back) + `Hydro-Tube Bubble Elevator` (Paws) + `Titan Y-Slingshot Launcher` (Hand) — Ride a 12 m glassy bubble elevator to a skyscraper ledge, anchor a 35 m zipline across the plaza, hover overhead, and rain 500 kg anvils.
3. **The Cooper's Hill Rube Goldberg**: `Grand Domino Top Hat` (Head) + `Auctioneer Bidding Specs` (Face) + `Acrobat Seesaw Launcher` (Back) + `Desert Quicksand Sandals` (Paws) + `Alpine Cheese-Wheel Roll` (Hand) — Start a frantic LOT #1 scrum inside a quicksand vortex, tip 8 giant dominoes into the pile, and roll a 1.8 m Swiss cheese wheel down the hill.
