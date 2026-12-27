# Frizzy Foe — 100-Wearable Master Catalog

Welcome to the authoritative **100-Wearable Master Catalog** for **Frizzy Foe**, spanning **30 currently implemented wearables (`#1–#30`)** sourced directly from [`rust/src/player/gear/catalog.rs`](../rust/src/player/gear/catalog.rs) and **70 newly curated, deduplicated wearable concepts (`#31–#100`)** organized across three creative pillars.

Every wearable fits cleanly into Frizzy Foe's **5-slot Wardrobe architecture** (`Head`, `Face`, `Back`, `Paws`, `Hand`), pairing an instant-gratification **`[V]` Active Ability** engineered for 60 Hz Jolt Physics ragdoll mayhem with a tactile **Passive Perk** and a signature **3D Wardrobe Preview Beat**. All 100 wearables are balanced to an exact **20 per slot** across the full catalog, with zero mechanical duplicates.

---

## Slot & Status Summary

| Slot | Implemented (`#1–#30`) | Pillar 1: Sci-Fi & Powers (`#31–#54`) | Pillar 2: Toys, Food & Slapstick (`#55–#77`) | Pillar 3: Satire & Ferret Mischief (`#78–#100`) | Proposed Subtotal | **Total** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Head** | 8 | 4 | 4 | 4 | 12 | **20** |
| **Face** | 5 | 5 | 5 | 5 | 15 | **20** |
| **Back** | 7 | 5 | 4 | 4 | 13 | **20** |
| **Paws** | 4 | 6 | 5 | 5 | 16 | **20** |
| **Hand** | 6 | 4 | 5 | 5 | 14 | **20** |
| **Total** | **30** | **24** | **23** | **23** | **70** | **100** |

---

## Part 1 — Implemented In-Game (`#1–#30`)

Live catalog entries mirrored directly from `GEAR_CATALOG` in `rust/src/player/gear/catalog.rs` (indices `0..30`, preserving original quick hotkeys `[1]`–`[7]` at `#1–#7`).

| # | Name | Slot | Active `[V]` Ability | Passive |
| :---: | :--- | :---: | :--- | :--- |
| #1 | **Red Solo Cup** | `Head` | **Party Popper** (2.5s CD) — Detonate a 7.5 m confetti shockwave that pops props skyward and startles nearby citizens. | +15% Chaos Score, +15% Dook Radius |
| #2 | **Roller Skates** | `Paws` | **Turbo Carve** (3.0s CD, 2.2s) — Ignite a 2.2 s high-speed skating surge that lets you drift-carve right through clutter. | 1.65x Move Speed, +25% Prop Push, Drift Momentum |
| #3 | **Golden Ladle** | `Hand` | **Grand Slam Whack** (2.8s CD, 0.45s) — Spin a blazing 360-degree whirlwind slam that bats every prop and NPC within 5.5 m. | 1.55x Attack Impulse, +20% Prop Push |
| #4 | **Hard Hat** | `Head` | **Wrecking Ram** (3.2s CD, 1.1s) — Lower your helmet and bull-rush forward for 1.1 s, plowing heavy props and crowds aside. | 1.85x Attack Impulse, +65% Prop Push Power |
| #5 | **Space Helmet** | `Head` | **Zero-G Bubble** (6.0s CD, 3.5s) — Project an 11 m anti-gravity dome for 3.5 s that gently floats props and NPCs skyward. | 0.46x Low-Gravity Lunar Physics |
| #6 | **Soda Jetpack** | `Back` | **Fizz Boost** (3.5s CD) — Uncork a foamy rocket super-surge upward and forward, blasting nearby clutter with exhaust. | Hold `[Space]` for Rocket Thrust, +10% Jump Boost |
| #7 | **Captain Hat** | `Head` | **Broadside Barrage** (4.5s CD) — Fire a booming cannonball salvo 16 m ahead that scatters props and tumbles bystanders. | 1.80x Swim Speed, +15% Chaos Score |
| #8 | **Wizard Hat** | `Head` | **Arcane Blink** (4.0s CD) — Blink 9 m forward in a starlight vortex, launching props and NPCs at both origin and arrival. | +15% Chaos Score, +25% Dook Radius |
| #9 | **Crown of Chaos** | `Head` | **Royal Edict** (5.0s CD) — Command a 14 m golden shockwave that sends every nearby citizen into instant mass panic. | +45% Chaos Score, +20% Dook Radius |
| #10 | **Laser Visor** | `Face` | **Cyclops Zapper** (2.8s CD, 0.45s) — Fire a 22 m ruby laser beam that blasts props and ragdolls NPCs straight along the line. | +20% Attack Impulse, +15% Chaos Score |
| #11 | **Googly Glasses** | `Face` | **Hypno-Dook** (3.8s CD) — Emit an 11 m dizzying war-dance pulse that pulls props and wobbling NPCs swirling inward. | +65% Dook Radius, +15% Chaos Score |
| #12 | **Snorkel Mask** | `Face` | **Tidal Geyser** (4.2s CD) — Erupt a pressurized water geyser beneath your paws, sky-launching you and nearby clutter. | +55% Swim Speed, +20% Jump Boost |
| #13 | **Rubber Duck Floatie** | `Back` | **Mega Bounce** (3.2s CD) — Release an elastic squeak-pulse that bounces nearby props and springs you high into the air. | Bouncy Ragdoll Physics, +40% Swim Speed |
| #14 | **Magnet Pack** | `Back` | **Ferret Singularity** (7.0s CD, 4.0s) — Spin a 4.0 s orbital vortex pulling props and NPCs around you, then fling the whole swarm! | +30% Prop Push, +15% Chaos Score |
| #15 | **Glider Wings** | `Back` | **Thermal Soar** (3.5s CD) — Beat your wings for an updraft burst, then hold `[Space]` mid-air to glide across districts. | Hold `[Space]` to Glide, -25% Gravity |
| #16 | **Spring Boots** | `Paws` | **Pogo Slam** (3.6s CD, 3.5s) — Vault sky-high on mega coils and unleash an 8.5 m ground-pound shockwave on touchdown. | +55% Jump Velocity, Bouncy Ragdoll |
| #17 | **Moon Flippers** | `Paws` | **Hydro Dash** (2.6s CD, 0.65s) — Blast a pressurized hydro-jet forward across land or water, scattering everything in your wake. | 2.0x Swim Speed, +15% Move Speed |
| #18 | **Leaf Blower** | `Hand` | **Gale Force** (4.5s CD, 2.5s) — Channel a sustained 2.5 s hurricane wind cone that scatters props and tumbles crowds. | +45% Prop Push Power |
| #19 | **Tuba Horn** | `Hand` | **Honk Shockwave** (3.0s CD, 0.45s) — Unleash a thunderous 13 m low-brass cone blast that ragdolls crowds and boosts chaos. | +40% Dook Radius, +25% Chaos Score |
| #20 | **Grapple Plunger** | `Hand` | **Plunger Yoink** (2.4s CD, 0.45s) — Shoot an 18 m suction tether that yanks props and NPCs toward you—or zips you forward. | +25% Attack Impulse, +20% Prop Push |
| #21 | **Chrono Goggles** | `Face` | **Bullet Time** (6.5s CD, 5.5s) — Slow vehicles, NPCs, props, gravity, and wind to 0.22x speed for 5.5 s while you move and smack at full 1.0x speed! | +15% Move Speed |
| #22 | **Chrono Stopwatch** | `Hand` | **Time Freeze** (7.5s CD, 5.5s) — Freeze the whole world dead for up to 5.5 s; every bump, whack, or throw queues up and detonates ALL AT ONCE on resume! | +20% Chaos Score |
| #23 | **Splatien Blaster** | `Hand` | **Splatien Launcher** (0.35s CD) — Rapid-fire up to 12 cute sticky alien octopuses onto props, NPCs & walls, wiggle cutely, then chain-detonate all on `[H]`! | +20% Chaos Score, +15% Attack Impulse |
| #24 | **Fireworks Pack** | `Back` | **Skyrocket Salvo** (3.8s CD) — Fire 5 wild spiraling bottle-rockets forward that streak erratically and burst in colorful multi-color chaos explosions! | +15% Move Speed, +20% Jump Velocity |
| #25 | **Disco Afro** | `Head` | **Funky Fever** (5.5s CD, 4.0s) — Drop a 13 m rainbow disco groove for 4.0 s forcing nearby NPCs into boogie dancing and hopping props before a beat-drop pop! | +35% Dook Radius, +20% Chaos Score |
| #26 | **Banana Peel Belt** | `Back` | **Slip-n-Slide** (2.6s CD) — Drop 4 giant banana peels (up to 12 live) that send touching NPCs or props flying in a cartoon slip-spin, plus a forward hop! | +20% Move Speed, +25% Prop Push |
| #27 | **Bowling Helmet** | `Head` | **Ferret Strike!** (4.2s CD, 1.8s) — Curl into a 1.8 s turbo bowling-ball roll plowing through props and crowds like pins with escalating Strike bonuses! | 2.1x Prop Push Power, Bouncy Ragdoll |
| #28 | **Gravity Boots** | `Paws` | **Stomp Quake** (4.0s CD, 0.35s) — Double-pulse 11 m seismic stomp: pulse 1 lifts every prop & NPC 4 m straight up, then 0.35 s later pulse 2 slams them outward! | 1.35x Gravity, 1.6x Attack Impulse, +50% Prop Push |
| #29 | **Shrink Ray Goggles** | `Face` | **Shrinky Zapper** (4.2s CD, 0.55s) — Fire an 18 m neon-green shrink beam that miniaturizes hit props and NPCs to 0.40x squeaky toy size for 8.0 s! | +25% Chaos Score, +25% Dook Radius |
| #30 | **Tornado Tail** | `Back` | **Ferret Twister** (6.0s CD, 3.5s) — Spin inside an 11.5 m cyclone funnel for 3.5 s that lifts and whips props & NPCs in a rising spiral before flinging them sky-high! | +20% Move Speed, 0.78x Gravity |

---

## Part 2 — Superpowers, Comic Sci-Fi & Physics-Bending Gadgets (`#31–#54`)

*24 brand-new wearables (**4 Head, 5 Face, 5 Back, 6 Paws, 4 Hand**) turning Jolt Physics rules inside out with comic-book scale shifts, telekinesis, portals, momentum swaps, and light-cycle chaos.*

### Head (`#31–#34`)

#### #31 — Ferretzilla Hood (`Head`)
- **Tagline**: *Pocket-sized menace, skyscraper-sized stomp.*
- **Active `[V]` — Kaiju Growth Spurt**: Inflates the ferret to 4.5× giant plush-monster scale for 7s with boosted Jolt mass, ground-shaking stomp shockwaves on every footstep, and a deep bass war-dook that sends carts, bikes, and fleeing NPCs tumbling like bath toys.
- **Passive**: +35% body mass, strong stagger resistance, and mini dust-ring thumps on every jump landing.
- **Why Kids & Adults Love It**: Kids stomp through Cul-de-Sacs & Pools like a cuddly Godzilla while adults combo giant scale with Spring Boots or Suburban Skate Park ramps to belly-flop entire plazas.
- **3D Preview Beat**: Ferret swells huge inside the Wardrobe studio until its giant fuzzy nose squishes flat against the camera glass, lets out a tiny squeaky bass roar, and pops back down.

#### #32 — Nano-Noodle Helmet (`Head`)
- **Tagline**: *Teacup-sized ferret, full-sized physics punch.*
- **Active `[V]` — Sub-Atomic Shrink**: Compresses the ferret to 0.25× ant-scale for 8s while preserving 100% collision impulse, letting you dart under fences and between NPC ankles to punt full-sized food trucks skyward like an invisible cannonball before snapping back to full size mid-crowd.
- **Passive**: Tighter turning radius, tiny hurtbox that slips through narrow gaps, and hilariously helium-pitched dooks while shrunk.
- **Why Kids & Adults Love It**: Kids crack up watching an inch-tall fuzzball bowl over giant citizens, while adults adore the classic comic "dense tiny-hero uppercut" gag and sneaking into tight museum or pier gaps.
- **3D Preview Beat**: Helmet visor snaps shut with a *pwoom*, shrinking the ferret to a fuzzy speck that violently headbutts a test dummy ten times its size into orbit.

#### #33 — Shadow-Dook Headband (`Head`)
- **Tagline**: *One ferret is mischief; five is an incident.*
- **Active `[V]` — Multi-Fuzz Clone Jutsu**: Poofs out 4 autonomous plush shadow-clone ferrets for 8s that mirror your sprints, jump-tackles, and dook-taunts at slight offset angles, dogpiling NPCs and multiplying prop collisions before vanishing in cartoon smoke puffs.
- **Passive**: +15% sprint speed and a dramatic fluttering ribbon trail that drops crisp afterimage silhouettes on dashes.
- **Why Kids & Adults Love It**: Kids cheer as a five-ferret ninja squad raids the Apple Orchard & Farm Market, and adults grin at the shameless shonen clone-jutsu parody while stacking fivefold grab-and-ram chaos.
- **3D Preview Beat**: Ferret crosses paws in a puff of smoke, spawning 3 clones that immediately bonk heads in a synchronized slapstick pileup.

#### #34 — Tesla Static Helmet (`Head`)
- **Tagline**: *Rub the rug, shock the whole plaza.*
- **Active `[V]` — Mega-Static Discharge**: Unloads stored static charge as an arcing chain-lightning bolt jumping across up to 8 nearby NPCs, metal props, and vehicles within 14m, frizzing every victim's hair upright and jolting them into synchronized electro-twitch ragdolls.
- **Passive**: Running, sliding, and rolling passively builds static charge (visibly puffing the ferret's plush fur out like a giant fuzzy dandelion) that scales bolt chain count and range.
- **Why Kids & Adults Love It**: Kids love rolling into a glowing fuzzball to give whole crowds spiky cartoon hair, while adults chain arcs across metal stalls at Peri-Urban Food Truck Park and Boardwalk Marina boats like a physics puzzle.
- **3D Preview Beat**: Ferret frantically rubs its back on the studio rug until its fur puffs into a glowing blue orb, then zaps a metal dummy whose wig launches straight upward.

### Face (`#35–#39`)

#### #35 — Psi-Crane Visor (`Face`)
- **Tagline**: *Mind over scattered street furniture.*
- **Active `[V]` — Telekinetic Lift & Slam**: Locks a glowing magenta psi-beam onto a cluster of props, chickens, NPCs, or a vehicle ahead, levitates them 6m into the air suspended under your aim reticle so you can swing them around like an invisible crane, then snaps them violently downward into a crater slam on release or re-tap.
- **Passive**: Subtly floats tiny loose clutter (apples, cups, cones) a few inches off the floor as you strut past.
- **Why Kids & Adults Love It**: Kids giggle dangling panicked NPCs and park benches overhead like action figures, while adults use hoisted vehicles as floating wrecking balls in the City Art Museum.
- **3D Preview Beat**: Ferret taps its glowing visor temple, levitates three crates into a tidy spinning triangle, and gleefully slams them down onto the test dummy.

#### #36 — Cryo-Breath Mask (`Face`)
- **Tagline**: *Instant NPC curling, zero chill.*
- **Active `[V]` — Sub-Zero Frost Breath**: Blasts a billowing cryogenic cone that encases NPCs and props inside chunky, low-friction sliding ice cubes for 6s and flash-freezes water surfaces into solid temporary ice bridges across the Boardwalk Marina or Aquarium pools.
- **Passive**: Exhales frosty cartoon puffs on every dook and gives nudged ice-blocks extra curling momentum.
- **Why Kids & Adults Love It**: Kids freeze citizens into giant ice cubes and bowl them down Carnival Pier, while adults play full-island curling lanes and freeze custom ice highways across open water.
- **3D Preview Beat**: Ferret inhales deeply and exhales a glittering frost blast that encases the studio dummy in a glossy ice cube that slides smoothly off-stage.

#### #37 — Quantum Swap-Shades (`Face`)
- **Tagline**: *Nice park bench—you take my sky-dive.*
- **Active `[V]` — Momentum-Transfer Swap**: Fires an entanglement reticle beam at any NPC, chicken, prop, or moving car up to 35m away and *instantly swaps positions and linear velocities*—handing your mid-air launch speed to them while placing you safely in their shoes.
- **Passive**: Tags the highest-speed or heaviest swappable target in view with a cheeky neon sci-fi bracket.
- **Why Kids & Adults Love It**: Kids burst out laughing trading places with bewildered chickens mid-leap, while adults pull galaxy-brain momentum-transfer trick shots off Metro Skybridge Plaza or oncoming traffic.
- **3D Preview Beat**: Ferret locks a cyan bracket onto a distant crate, flashes with a *vwoop*, and suddenly the crate poses heroically on the turntable while the ferret pokes out from the back shelf.

#### #38 — Phase-Shift Cyber-Visor (`Face`)
- **Tagline**: *Walls are optional; personal space is explosive.*
- **Active `[V]` — Quantum Phase-Walk**: Turns the ferret shimmering holographic-cyan and intangible to props, fences, vehicles, and NPCs for 4s so you trot straight through solid obstacles, then re-solidifies with a crisp **matter-displacement pop** that blasts anyone overlapping your space skyward.
- **Passive**: Prevents stumble/flinch from minor prop bumps and adds a brief phase-flicker grace window after big ragdoll hits.
- **Why Kids & Adults Love It**: Kids giggle ghosting straight through moving cars and museum displays like a cyber-superhero, while adults time the re-materialization pop inside packed crowds or vehicle cabins for absurd ejection launches.
- **3D Preview Beat**: Ferret flickers translucent cyan, strolls casually right through a solid crate, then re-solidifies inside it to pop the planks outward.

#### #39 — Mass-Scrambler Monocle (`Face`)
- **Tagline**: *Heavy cars float; apples hit like anvils.*
- **Active `[V]` — Physics Mass Flip**: Sweeps a crackling amber grid across a 12m cone for 8s that inverts Jolt rigid-body masses—turning vans, benches, and statues featherlight so a gentle boop punts them over rooftops, while turning apples, cups, and chickens into 200 kg wrecking balls.
- **Passive**: Projects tiny comic `0.1 kg` / `999 kg` sci-fi readout tags over scrambled objects and boosts nose-boop impulse by +25%.
- **Why Kids & Adults Love It**: Kids howl watching a single apple smash a picnic table flat while a delivery truck cartwheels from a paw tap, and adults weaponize 200 kg chickens as unstoppable bowling balls.
- **3D Preview Beat**: Ferret adjusts its glowing monocle, zaps an anvil and an apple, effortlessly flicks the anvil into orbit with one paw, and watches the apple dent the studio floor.

### Back (`#40–#44`)

#### #40 — Holo-Hamster Shield Pack (`Back`)
- **Tagline**: *Inside every great ferret is a glowing pinball.*
- **Active `[V]` — Plasma-Ball Ricochet**: Deploys an expandable neon energy sphere around the ferret for 8s that turns you into a high-restitution sci-fi pinball—every rebound off a wall, vehicle, or NPC ramps your velocity, fires an expanding knockback ring, and lets you skim across Boardwalk Marina water.
- **Passive**: Auto-absorbs one heavy ragdoll impact every 10s with a crisp forcefield ping that rebounds the attacker.
- **Why Kids & Adults Love It**: Kids bounce gleefully inside a glowing cyber-hamster ball across the Country Fairground, while adults chain alley-wall pinball rebounds to break the sound barrier.
- **3D Preview Beat**: Pack inflates a glowing cyan sphere around the ferret, who happily scampers inside while pinballing cleanly off all four walls of the Wardrobe box.

#### #41 — Recall-Loop Thruster (`Back`)
- **Tagline**: *Undo your wipeout at 60 mph.*
- **Active `[V]` — Ghost-Trail Rewind**: Instantly zips the ferret backward along its last 3.5 seconds of recorded motion with VHS-rewind audio and holographic afterimages, leaving behind an exploding temporal-echo decoy at your departure spot that ragdolls nearby pursuers.
- **Passive**: Spools a faint glowing breadcrumb ribbon showing your exact recall landing point and cancels ragdoll fall impact on rewind.
- **Why Kids & Adults Love It**: Kids crack up yeeting themselves off piers and ramps just to zip backward to safety, while adults bait angry NPC mobs off the Metro Skybridge ledge and blink back as the crowd sails over.
- **3D Preview Beat**: Ferret sprints boldly off the preview pedestal into a dramatic splat, triggers its thruster, and rewinds in reverse video straight back into a heroic stance.

#### #42 — Elastic-Noodle Rig (`Back`)
- **Tagline**: *30 feet of weaponized plush slinky.*
- **Active `[V]` — Slingshot Noodle Snap**: Anchors the ferret's hind paws to the ground while stretching your torso up to 10m in any direction (whipping your head around to clothesline crowds and props), then releases to slingshot your whole body forward like a giant rubber band.
- **Passive**: Grants 2.5× cartoon elastic spine stretch during ragdoll tumbles and vehicle collisions so every crash becomes a bouncing noodle gag.
- **Why Kids & Adults Love It**: Kids lose it watching a ridiculously long stretchy ferret snap across the Apple Orchard, while adults turn themselves into a precision living catapult for Suburban Skate Park roof transfers.
- **3D Preview Beat**: Ferret plants its back feet, stretches its fuzzy torso comically across the whole studio to boop a dummy, then *TWANG*s back into a wobbly plush coil.

#### #43 — Kinetic Jump-Pad Dispenser (`Back`)
- **Tagline**: *Turn any sidewalk into an involuntary space program.*
- **Active `[V]` — Deploy Repulsor Pad**: Drops a glowing chevron-lit hexagonal bounce pad (up to 3 persistent pads active at once on floors, ramps, or walls) that catapults any NPC, chicken, prop, BMX, or ferret touching it along the pad's normal with a juicy *BOING-BWOMP*.
- **Passive**: Touching your own pads grants an instant mid-air double-jump refresh and +20% air steering.
- **Why Kids & Adults Love It**: Kids plant bounce traps outside Peri-Urban Food Truck Park to launch pedestrians onto awnings, while adults angle 3 pads into endless wall-to-wall ping-pong loops or catapult cars over the Planetarium.
- **3D Preview Beat**: Pack pops two glowing pads onto opposite studio walls, trapping a flailing test dummy in an endless high-speed ping-pong rally behind the smug ferret.

#### #44 — Pocket-Void Gulp Pack (`Back`)
- **Tagline**: *Steal an entire room; deliver it at Mach 1.*
- **Active `[V]` — Singularity Swallow & Belch**: First tap opens a tiny chirping purple black hole on your back that inhales and stores up to 10 nearby props or chickens in pocket-space; second tap violently supernova-belches the entire stored pile forward at 28 m/s wherever you aim.
- **Passive**: Backpack visibly swells, glows, and softly clinks with each swallowed item, giving the ferret a comical overloaded waddle when stuffed full.
- **Why Kids & Adults Love It**: Kids giggle vacuuming up a whole flock of chickens and unleashing a feathered cannon-avalanche, while adults smuggle 10 Marina barrels across the island to blast straight through the City Art Museum.
- **3D Preview Beat**: Pack opens a sparkling mini black hole, slurps four props inside with a loud *SCHLURP*, vibrates furiously, and belches them all into the studio ceiling.

### Paws (`#45–#50`)

#### #45 — Mag-Cling Wall-Walkers (`Paws`)
- **Tagline**: *Spider-Ferret ignores horizontal privilege.*
- **Active `[V]` — Magnetic Surface Lock**: Activates glowing flux-ring mag-boots for 10s that align your local "down" vector to any surface you touch—letting you scamper straight up skyscrapers, upside-down underneath Metro Skybridge Plaza, or hitchhike on speeding cars while dragging loose metal clutter along.
- **Passive**: Auto-clings cleanly to moving vehicle roofs and vertical Suburban Skate Park half-pipe walls without sliding off.
- **Why Kids & Adults Love It**: Kids cheer running straight up the Planetarium dome like Spider-Man, while adults surf upside-down under bridges or ride speeding traffic while firing other Hand gadgets.
- **3D Preview Beat**: Ferret powers on bright blue paw-magnets, trots smoothly straight up the Wardrobe side wall, and waves cheerfully upside-down from the ceiling.

#### #46 — Horizon-Flipper Paws (`Paws`)
- **Tagline**: *Gravity is now pointing down Main Street.*
- **Active `[V]` — 90° Street Tilt**: Projects a shimmering amber gravity-grid 15m ahead for 4.5s that rotates local gravity sideways along your facing direction, causing benches, stalls, cars, NPCs, and chickens to suddenly "fall" horizontally down the entire street in a roaring sideways avalanche.
- **Passive**: Cancels steep-slope speed penalties so you sprint up hills and canyon walls effortlessly.
- **Why Kids & Adults Love It**: Kids burst into hysterics watching a whole neighborhood tip sideways like a shaken toy box, while adults channel pure *Inception* hallway-fight physics down City Art Museum corridors and the Skybridge.
- **3D Preview Beat**: Ferret stomps a glowing sideways arrow onto the floor and every prop and dummy in the studio immediately tumbles horizontally into a pile against the right glass wall.

#### #47 — Mach-Blur Speedster Sneakers (`Paws`)
- **Tagline**: *Outrun your own hat.*
- **Active `[V]` — Mach-Dook Slipstream**: Rockets the ferret at blistering speed-force velocity for 4s while leaving a crackling golden sonic-wake behind you—whipping every NPC, prop, and parked bike you pass into a spinning draft-tumble and letting you skim cleanly over water at full speed.
- **Passive**: Continuously ramps top sprint speed and golden lightning footprints along straightaways, with dramatic spark-slide brakes on sharp turns.
- **Why Kids & Adults Love It**: Kids tear across the 4 km island in a trail of cartoon superhero lightning, while adults carve high-speed figure-eights around crowds to yank everyone into a synchronized slipstream spin.
- **3D Preview Beat**: Ferret zips in a golden blur around the Wardrobe turntable so fast its headwear floats stationary in midair for a beat before snapping back onto its head.

#### #48 — Zero-Friction Lab Booties (`Paws`)
- **Tagline**: *Physics 101: "Assume friction equals zero."*
- **Active `[V]` — Friction-Nullify Wave**: Strips surface friction (`μ = 0`) from your paws and a 10m quantum-slick zone around you for 7s—preserving 100% momentum so you penguin-slide endlessly up and down hills while nearby NPCs and vehicles hydroplane helplessly with zero brakes.
- **Passive**: Ragdolling mid-sprint turns the ferret into a gleaming low-drag curling stone with massive slide carry over grass, tarmac, and ramps.
- **Why Kids & Adults Love It**: Kids belly-slide nonstop from the Apple Orchard hill all the way down to Boardwalk Marina, while adults laugh out loud at a literal textbook physics joke turning an intersection into bumper-cars on ice.
- **3D Preview Beat**: Ferret takes one tiny experimental step, flashes twinkling cartoon slip-sparks, and glides endlessly back and forth across the studio floor like an air-hockey puck.

#### #49 — Hard-Light Ribbon Paws (`Paws`)
- **Tagline**: *Cut off traffic in glowing synthwave style.*
- **Active `[V]` — Light-Wall Ribbon**: Emits a solid 1.4m-tall glowing holographic laser-wall directly behind your running path for 6s (up to 30m long) that vehicles ricochet off, chasing NPCs clothesline themselves over, and rolling props bounce between before it shatters into neon voxels.
- **Passive**: Paints a crisp glowing retro-grid trail under your paws and tightens sharp cornering control.
- **Why Kids & Adults Love It**: Kids draw glowing neon mazes around chickens at the Country Fairground, while adults pull classic *Tron* light-cycle cutoffs across busy boulevards and box crowds inside custom glowing arenas.
- **3D Preview Beat**: Ferret sprints a neat neon-cyan square around the studio dummy, sealing it in a glowing cube before the hard-light wall shatters into sparkling pixels.

#### #50 — Tectonic Pillar Greaves (`Paws`)
- **Tagline**: *Pop-up rock ramps on demand.*
- **Active `[V]` — Earth-Pillar Erupt**: Stomps a glowing rune 3m ahead that thrusts a solid 4m angled stone ramp-pillar straight out of the ground (up to 3 active for 8s), violently launching anything standing above it sky-high and leaving instant stunt ramps anywhere on the island.
- **Passive**: Heavy rock-clack footsteps and +25% resistance to being pushed around by wind gusts, waves, or bumping props.
- **Why Kids & Adults Love It**: Kids pop stone pillars under unsuspecting NPCs and carts to launch them like pop-up toast, while adults sculpt mid-chase BMX jump ramps and roadside car-flippers anywhere on the map.
- **3D Preview Beat**: Ferret stomps a glowing rune; a chunky stone pillar shoots up beneath the studio dummy, launching it out of frame while the ferret nails a superhero landing.

### Hand (`#51–#54`)

#### #51 — Wormhole Portal Wand (`Hand`)
- **Tagline**: *Now you're thinking with ferrets.*
- **Active `[V]` — Dual-Link Wormhole**: Alternates firing glowing **Orange** and **Teal** 2.5m wormhole hoops onto any surface or ground up to 40m away—ferrets, NPCs, chickens, props, projectiles, and even rolling vehicles entering one hoop rocket cleanly out the other with 100% conserved momentum.
- **Passive**: Renders color-coded holographic portal-link pings through walls so you always spot your active exit angle.
- **Why Kids & Adults Love It**: Kids place one hoop under a strolling citizen and the exit high on a wall for endless slapstick sky-drops, while adults build infinite falling-acceleration loops at Metro Skybridge Plaza or warp Suburban Skate Park launches across landmarks.
- **3D Preview Beat**: Ferret pops an orange hoop on the floor and a teal hoop on the ceiling, diving through to loop endlessly past the camera waving cheerfully each pass.

#### #52 — Kinetic Boomerang Disc (`Hand`)
- **Tagline**: *One throw, six glorious clangs.*
- **Active `[V]` — 6-Bounce Ricochet Throw**: Hurls the gleaming star-spangled vibranium saucer at 32 m/s where it auto-ricochets across up to 6 nearby NPCs, props, and walls with escalating musical *CLANG!* pitch and knockback before curving back to your paw (catching it trims cooldown by 50%).
- **Passive**: Sprinting angles the disc forward like a mini comic-hero buckler that sparks aside light incoming bumps.
- **Why Kids & Adults Love It**: Kids cheer as a single throw clears an entire alley of crates and fleeing citizens, while adults bank trick-shots around City Art Museum pillars to chain 6-hit combos and nail the return catch.
- **3D Preview Beat**: Ferret flings the gleaming disc; it ricochets *TING-TANG-TONG-BONG!* off all four studio walls and bonks the dummy twice before snapping smoothly back onto the ferret's paw.

#### #53 — Hyper-Winch Coupler (`Hand`)
- **Tagline**: *Connect any two bad ideas with a plasma bungee.*
- **Active `[V]` — Dual-Object Energy Winch**: First tap tags Object A (prop, NPC, vehicle, or wall) with a glowing magnetic node; second tap tags Object B and snaps a taut neon plasma-winch between them (up to 4 live links) that forcefully reels the two objects slamming straight into each other.
- **Passive**: Glowing tether cords shift from cyan to bright orange under high Jolt tension right before snapping with a shower of sparks.
- **Why Kids & Adults Love It**: Kids giggle linking a grumpy pedestrian to a fleeing chicken or a park bench to a passing van, while adults engineer chaotic *Just Cause* Rube Goldberg contraptions across Carnival Pier and Peri-Urban Food Truck Park.
- **3D Preview Beat**: Ferret tags two crates on opposite sides of the studio—a humming plasma winch snaps taut and slams both crates together in a cartoon burst of sparks.

#### #54 — Mjolnir Plush-Hammer (`Hand`)
- **Tagline**: *Worthy ferrets only; 10,000 kg for everyone else.*
- **Active `[V]` — Unworthy Pin & Flying Recall**: First tap hurls the runic space-hammer forward where it sticks directly onto whatever prop, car hood, or ragdoll NPC it hits—pinning them down under 10,000 kg of "unworthy" cosmic weight so they flail helplessly beneath it; second tap rockets the hammer straight back to your paw through anything in its path with a booming thunderclap.
- **Passive**: Resting the hammer on any vehicle hood comically compresses its suspension flat to the asphalt until recalled.
- **Why Kids & Adults Love It**: Kids roar laughing watching a giant truck tilt nose-down under one tiny toy hammer, while adults pin an NPC, jog behind a whole crowd, and recall the hammer straight through the bowling lane.
- **3D Preview Beat**: Ferret casually sets the tiny hammer atop the test dummy (who squishes flat trying in vain to budge it), then holds out one paw to zip it back with a dramatic thunder-flash.

---

## Part 3 — Silly Toys, Food Chaos, Animals & Cartoon Slapstick (`#55–#77`)

*23 brand-new wearables (**4 Head, 5 Face, 4 Back, 5 Paws, 5 Hand**) packed with Saturday-morning slapstick, messy food comedy, rowdy critters, and timeless toy-chest anarchy.*

### Head (`#55–#58`)

#### #55 — Rooster Crown (`Head`)
- **Tagline**: *Supreme sovereign of poultry pandemonium.*
- **Active `[V]` — Cock-a-Doodle Stampede**: Lets out a booming crow that summons a wedge of 7 frantic physics chickens bursting from behind the ferret, body-checking props, knocking NPCs off bikes, and pecking clutter skyward for 6s before poofing into feathers.
- **Passive**: Wild island chickens form a waddling parade behind you and furiously peck any NPC who bumps you.
- **Why Kids & Adults Love It**: Kids scream with glee commanding a feathered stampede while adults get instant classic Cucco-revenge nostalgia.
- **3D Preview Beat**: Ferret puffs its chest and crows as three tiny chickens pop out behind its ears flapping across the turntable.

#### #56 — Fiesta Piñata Sombrero (`Head`)
- **Tagline**: *Hit the jackpot, start a riot.*
- **Active `[V]` — Candy Scramble Burst**: Cracks open in a shower of 18 oversized glossy jawbreakers and gummies that ricochet across the ground; every nearby NPC drops everything and full-speed dive-tackles into a slapstick rugby pileup to grab them.
- **Passive**: Heavy ragdoll collisions or vehicle bumps spill bonus bouncing candies that trigger mini NPC scrambles.
- **Why Kids & Adults Love It**: Kids adore flooding the island in neon candy, and adults lose it watching dignified City Art Museum visitors elbow-drop each other for a butterscotch.
- **3D Preview Beat**: A miniature striped stick boinks the piñata hat once, showering rainbow candies the ferret tries to catch on its nose.

#### #57 — Toy Train Conductor Cap (`Head`)
- **Tagline**: *All aboard the whip-crack express.*
- **Active `[V]` — Conga Express Coupling**: Blows a loud wooden *CHOO-CHOO!* whistle that links up to 5 nearby NPCs or props behind the ferret with invisible elastic train couplers for 6s, letting sharp corners whip-crack the caboose into orbit via Jolt pendulum momentum.
- **Passive**: Sustained sprinting builds rhythmic white cotton-puff steam rings out of the mini brass smokestack with a gentle momentum boost.
- **Why Kids & Adults Love It**: Kids love hauling a choo-choo train of screaming townsfolk down Carnival Pier, while adults immediately weaponize whip-crack physics around lamp posts.
- **3D Preview Beat**: Ferret tugs an imaginary whistle cord; two crisp smoke rings puff from the cap while its tail chugs like a piston.

#### #58 — Buzzing Beehive Wig (`Head`)
- **Tagline**: *Sweet revenge with wings.*
- **Active `[V]` — Honey-Tag Bee Chase**: Flicks a sticky golden honey glob onto an NPC, prop, or BMX, unleashing a chubby cartoon bee swarm that chases the honeyed target for 5s and turns them into a flailing human pinball sprinting for the nearest fountain or ocean.
- **Passive**: Any NPC who shoves you gets immediately swarmed by grumpy hat-bees for 3s while glossy honey drips coat headbutted props.
- **Why Kids & Adults Love It**: Kids crack up watching townsfolk sprint in wild circles chased by cartoon bees, and adults instantly smile at the timeless Looney Tunes beehive gag.
- **3D Preview Beat**: Three chubby cartoon bees orbit the striped hive until one boops the ferret's snout, making it go cross-eyed.

### Face (`#59–#63`)

#### #59 — Bubble-Wand Snout Ring (`Face`)
- **Tagline**: *Pop goes the pedestrian.*
- **Active `[V]` — Zorbing Soap-Sphere**: Blows giant wobbling iridescent soap bubbles forward that engulf touching props, chickens, or bewildered NPCs inside **bouncy rolling zorbing spheres**—ricocheting down streets, merging into bigger multi-NPC mega-bubbles on collision, and bouncing off curbs for 5s before a slippery *BLOOP!* suds-burst.
- **Passive**: Sprinting leaves sparkling trail bubbles that lightly cushion ragdoll landings with a soapy bounce.
- **Why Kids & Adults Love It**: Kids squeal trapping grumpy NPCs in giant bouncing hamster-soap orbs, while adults merge three pedestrians into one mega-bubble bowling straight down Fountain Square.
- **3D Preview Beat**: Ferret puffs its cheeks and blows a massive rainbow bubble that engulfs a mini studio duck and bounces cleanly twice across the turntable before popping into suds.

#### #60 — Watermelon Seed-Spitter Smile (`Face`)
- **Tagline**: *Summer picnic, fully automatic.*
- **Active `[V]` — Rapid-Fire Pip Gatling**: Puffs chipmunk cheeks to unleash a frantic 2s *ptoo-ptoo-ptoo!* machine-gun stream of 24 glossy black seeds whose crisp micro-impulses juggle airborne props, spin NPCs like tops, and rattle parked cars.
- **Passive**: Landing hops splash cute pink watermelon mist and grant a snappy chew-hop rhythm when bouncing off props.
- **Why Kids & Adults Love It**: Kids laugh nonstop at the goofy watermelon grin and *ptoo-ptoo-ptoo* cadence, while adults unlock absurd airborne cartoon prop-juggling combos.
- **3D Preview Beat**: Ferret chomps the bright red slice and rapid-fires a volley of tiny black seeds that *ping* harmlessly off the camera lens.

#### #61 — Party-Blower Kazoo Mask (`Face`)
- **Tagline**: *Five meters of weaponized giggles.*
- **Active `[V]` — Tickle-Feather Unfurl**: Blasts a loud *FWEET-BRZZZT!* as the polka-dot paper horn shoots out to a 4.5m lance tipped with a fluffy pink feather, tickling targeted NPCs in the ribs so they collapse into helpless laughing-and-kicking floor flops while startling chickens skyward.
- **Passive**: Ragdoll bumps emit an embarrassed squeak-toot that makes nearby NPCs spin around looking confused.
- **Why Kids & Adults Love It**: Kids love the goofy party-horn tickle-attack, and adults adore sniping smug joggers into helpless laughing piles from across the street.
- **3D Preview Beat**: The curled paper horn snaps straight toward the viewer with a fluttering feather tip, tickling the screen edge before zipping back up.

#### #62 — Sticky Frog-Tongue Snout (`Face`)
- **Tagline**: *Gulp now, spitball later.*
- **Active `[V]` — Ribbit-Gulp Spitball**: Snaps a stretchy 5m glossy frog tongue forward to swallow a loose prop or chicken whole into comically ballooned cheeks for up to 4s—press `[V]` again to spit it out as a slick high-speed spitball that ricochets 3 times! (Licking a full-sized NPC gives a sloppy wet cartoon face-slap that steals their hat and sends them recoiling in disgust.)
- **Passive**: Bite-grabbed props stay glued effortlessly in your jaws even through full ragdoll tumbles.
- **Why Kids & Adults Love It**: Kids giggle wildly at the giant stuffed-cheek waddle and wet *SPLORT!* launch, while adults enjoy nostalgic Yoshi and quarter-machine sticky-hand chaos.
- **3D Preview Beat**: Big cartoon frog eyes blink out of sync, then the pink tongue zips offscreen, gulps a plush apple into huge cheeks, and spits it bouncing across the stage.

#### #63 — Spaghetti & Meatball Mustache (`Face`)
- **Tagline**: *That's-a spicy rolling boulder.*
- **Active `[V]` — Mama Mia Meatball Roll**: Slurps a dramatic noodle inhale and launches a steaming, oversized 1.2m **Giant Saucy Meatball** (up to 3 live for 8s) that barrels down streets and island hills picking up Jolt rolling speed, bouncing wildly off curbs and walls while leaving glossy marinara skid trails and bowling crowds into saucy ragdoll spins.
- **Passive**: Headbutts and ragdoll faceplants flick glossy marinara splats onto NPCs (making them stop to indignantly wipe their shirts) while your rolling meatballs gain bonus downhill momentum on island slopes.
- **Why Kids & Adults Love It**: Kids howl unleashing three gigantic bouncing meatballs straight down Scenic Falls Viewpoint or Carnival Pier, while adults immediately turn sloped districts into a classic *Donkey Kong* pasta avalanche.
- **3D Preview Beat**: Ferret slurps one hanging mustache noodle with a vibrating *SCHLRRRP!* right before coughing out a giant steaming meatball that ricochets clean across the turntable.

### Back (`#64–#67`)

#### #64 — Giant Whoopee Cushion Pack (`Back`)
- **Tagline**: *Maximum pffft, minimum dignity.*
- **Active `[V]` — Pffft-Propulsion Deflation**: Blasts a thunderous *PFFFRRRBBBT!* that rockets the ferret forward in a wild, sputtering deflated-balloon corkscrew zig-zag along the ground while leaving a lime-green stink cloud that makes NPCs pinch their noses and faint into dramatic ragdolls.
- **Passive**: Every ragdoll back-flop lets out an involuntary squeaky *prrt!* with a tiny sideways comedy scoot.
- **Why Kids & Adults Love It**: Kids collapse laughing at giant fart-balloon physics, and adults laugh equally hard clearing out the entire Peri-Urban Food Truck Park in one theatrical toot.
- **3D Preview Beat**: The glossy pink cushion inflates huge, then sputters around the turntable in a dizzying *pfffrrrt!* spiral trailing little green puff rings.

#### #65 — Carnival Popcorn Kettle Pack (`Back`)
- **Tagline**: *Turn any plaza into a hot skillet.*
- **Active `[V]` — Butter-Pop Chain Reaction**: Sprays 25 bouncing kernels over 3.5s that *POP!* moments after landing into giant fluffy buttered popcorn puffs—each pop delivers a snappy upward impulse that turns sidewalks or cozy building interiors into a chaotic hot-skillet bounce frenzy.
- **Passive**: Sprinting audibly rattles kernels inside the red-striped glass box, popping stray buttery puffs whenever you take a big collision.
- **Why Kids & Adults Love It**: Kids adore burying streets in exploding giant popcorn, while adults lock NPCs in a tight doorway and turn it into a human microwave bag.
- **3D Preview Beat**: Kernels rattle faster inside the glass kettle until the hinged lid pops open with oversized fluffy popcorn bouncing off the ferret's head.

#### #66 — Wacky Inflatable Tube-Man Pack (`Back`)
- **Tagline**: *Car-lot energy, weaponized.*
- **Active `[V]` — Full-Blast Flail Frenzy**: Cranks the back-mounted fan to turbo for 5s, whipping a towering 3.5m multi-segment ragdoll neon tube-man into chaotic 360° noodle-arm backhands that swat props, cyclists, and NPCs flying while comically buffeting the ferret's own balance.
- **Passive**: Even while standing still, the bug-eyed grinning tube-man waves enthusiastically in the island breeze, turning a tiny ferret into a landmark.
- **Why Kids & Adults Love It**: Pure slapstick visual absurdity for kids and peak car-dealership sandbox comedy for adults the instant it inflates.
- **3D Preview Beat**: The neon-yellow tube-man shoots skyward from the backpack and immediately flails both noodle arms so hard it bonks the studio light.

#### #67 — Bubble-Wrap Armor Cape (`Back`)
- **Tagline**: *Forbidden shipping-crate dopamine.*
- **Active `[V]` — Mega-Sheet Chain-Pop**: Fires a rapid *POP-POP-POP-BOOM!* staccato detonation across all 12 oversized cape bubbles over 0.8s, pulsing crisp sequential shockwaves that rattle clutter off tables and bounce nearby NPCs in rhythm before auto-reinflating with a crinkle.
- **Passive**: Incoming ragdoll impacts pop 1–2 armor bubbles with juicy ASMR audio, converting knockback stun into smooth forward tumble momentum while bubbles remain.
- **Why Kids & Adults Love It**: Kids obsess over the machine-gun bubble-pop soundscape, while adults get the primal satisfaction of stomping giant shipping bubble wrap at superhero scale.
- **3D Preview Beat**: Ferret strikes a heroic cape pose as three giant translucent bubbles visibly bulge and *POP-POP-POP!* in sequence.

### Paws (`#68–#72`)

#### #68 — Oversized Squeaky Clown Shoes (`Paws`)
- **Tagline**: *Honk softly and trip a big crowd.*
- **Active `[V]` — Honk-Step Trip-Up**: Launches a 4s exaggerated high-knee parade march whose huge *HONK-SQUEAK!* footfalls send comedic low ground-wobbles that make nearby NPCs cross their ankles, windmill their arms, and faceplant straight forward.
- **Passive**: Every step plays pitch-scaled rubber squeaks, and hard stops trigger dusty cartoon heel-skid slides.
- **Why Kids & Adults Love It**: Kids giggle nonstop at the giant floppy squeak-steps, and adults love watching an entire sidewalk of stiff pedestrians trip over their own shoelaces in Looney Tunes unison.
- **3D Preview Beat**: Ferret stomps one enormous red clown shoe with a loud *HONK!*, trips over its own other curled toe, and pops right back up grinning.

#### #69 — Plush Shark-Chomp Slippers (`Paws`)
- **Tagline**: *Ankle-biting, now with felt fins.*
- **Active `[V]` — Carpet-Shark Ankle Chomp**: Lunges in a low belly-skid bite slide with hinged felt shark jaws snapping wide, latching onto an NPC's ankle or BMX tire for 2.5s in a frantic hopping tug-of-war before shake-flinging them sideways.
- **Passive**: Swimming sprouts a cute twin dorsal-fin wake with brisker paddle speed while the soft plush jaws chatter excitedly near chickens.
- **Why Kids & Adults Love It**: Kids adore cuddly chomping shark slippers, while adults howl latching onto a jogging islander's shin and getting dragged half a block down Boardwalk Marina.
- **3D Preview Beat**: Ferret wiggles its paws side-to-side as both fuzzy shark slippers rhythmically chomp at a dangling rubber fish.

#### #70 — Jack-in-the-Box Spring Clogs (`Paws`)
- **Tagline**: *Wait for the jingle... BOING!*
- **Active `[V]` — Pop-Goes-the-Ferret Ambush**: Crouches inside a rattling striped wooden toy box for 1.5s while playing a cheeky wind-up music-box tune that lures curious nearby NPCs to lean right over it—then *BOING!* erupts upward on coiled springs, sky-uppercutting every snooping bystander in paper stars.
- **Passive**: Holding crouch softly winds a brass ankle-crank to prime a tiny burst on your next hop.
- **Why Kids & Adults Love It**: Kids delight in hiding inside the jingling box for jump-scare *BOING!* launches, while adults master baiting whole crowds at the Country Fairground into one massive sky-shot.
- **3D Preview Beat**: Ferret tucks neatly into a striped toy box, a brass crank spins twice, and *BOING!* it explodes back out with spring clogs wobbling.

#### #71 — Sizzling Waffle-Iron Stompers (`Paws`)
- **Tagline**: *Crispy, golden, and two-dimensional.*
- **Active `[V]` — Pancake-Press Flatten**: Clamps steaming mini waffle-irons onto the target right ahead, squashing an NPC or prop comically flat like a crisp Belgian waffle for 4s (making them flutter and cartwheel like cardboard!) while popping out a steaming throwable waffle frisbee.
- **Passive**: Sprinting leaves brief steaming butter-pat prints that hungry island chickens eagerly chase.
- **Why Kids & Adults Love It**: Watching a burly islander squashed flat as a cartoon waffle and fluttering away in the breeze is universal Saturday-morning slapstick gold.
- **3D Preview Beat**: Ferret hops once, clamps both chrome waffle-irons with a crisp *PSSSHT!* of steam, and pops out a perfect golden waffle frisbee.

#### #72 — Snap-Brick Toy Slippers (`Paws`)
- **Tagline**: *Barefoot mayhem, bottled.*
- **Active `[V]` — Midnight Brick Spill**: Kicks a rattling fan of 12 colorful chunky plastic interlocking bricks across the floor; any NPC stepping on one immediately bursts into a frantic one-footed *YOWCH!* toe-clutching hop-dance, careening blindly into neighbors and props in a domino chain.
- **Passive**: Plush ferret paws are 100% immune to brick-pain, and sprinting scatters tiny plastic studs that audibly rattle passing bikes.
- **Why Kids & Adults Love It**: Kids laugh hysterically at the hopping cartoon toe-stub dance, while every adult who has ever stepped on a toy brick in the dark feels instant cathartic comedy.
- **3D Preview Beat**: Ferret casually kicks three bright plastic bricks across the turntable, skips lightly over them, and gives a smug little wink.

### Hand (`#73–#77`)

#### #73 — Helium Balloon Bunch (`Hand`)
- **Tagline**: *Gravity is optional; four balloons recommended.*
- **Active `[V]` — Buoyancy Tie-Up**: Ties a glossy helium balloon onto any prop, chicken, NPC, or BMX you tap—stack up to 5 balloons on one target to tune real 60 Hz upward lift from tippy moon-wobble (1) to drifting serenely over rooftops (4–5) until branches or a whack pop them.
- **Passive**: Carrying the spare colorful bouquet gives your ferret floatier jump hang-time and cheerful rubber balloon squeaks on sharp turns.
- **Why Kids & Adults Love It**: Kids giggle floating chickens and park benches into the clouds, while adults immediately engineer five-balloon flying BMX contraptions.
- **3D Preview Beat**: Ferret tries to hold down four glossy balloons that briefly lift its back paws right off the studio turntable.

#### #74 — Cotton-Candy Katamari Cone (`Hand`)
- **Tagline**: *Sweet, sticky, unstoppable snowball.*
- **Active `[V]` — Sugar-Swirl Roll-Up**: Spins a giant sticky pink-and-blue cotton-candy ball in front of your paws for 6s that physically glues apples, cones, trash cans, chickens, and flailing NPCs into a growing Katamari clump you can unleash rolling downhill.
- **Passive**: Nearby tiny props subtly wobble and tug toward your sugary swirl with pastel sparkle trails.
- **Why Kids & Adults Love It**: Kids thrill at building a giant candy monster-ball out of the whole boardwalk, and adults get pure nostalgic *Katamari Damacy* bliss inside a 60 Hz ragdoll sandbox.
- **3D Preview Beat**: Ferret rolls a fluffy pink sugar orb that picks up a toy cone, a miniature apple, and a tiny confused rubber duck as it spins.

#### #75 — Custard Pie Platter (`Hand`)
- **Tagline**: *The undisputed monarch of comedy.*
- **Active `[V]` — Whipped-Cream Bullseye**: Flings a towering custard pie in a crisp cartoon arc—face hits coat an NPC's head in fluffy white cream (triggering 4s of blind arms-out stumbling and a classic backward pratfall) while splatting cream across nearby bystanders and windshields with a juicy *SPLAT!*
- **Passive**: Close-range sprint bumps with the platter deliver an instant drive-by face-mush pie smash.
- **Why Kids & Adults Love It**: Pie-in-the-face is the oldest joke in cinema for a reason—kids howl at the messy blind stumble and adults savor the timeless Three Stooges / Looney Tunes execution.
- **3D Preview Beat**: Ferret balances a towering whipped-cream pie on one paw, fake-tosses it toward the camera, and licks a dollop off the rim.

#### #76 — Screaming Rubber Chicken (`Hand`)
- **Tagline**: *One bonk, infinite squawks.*
- **Active `[V]` — Contagious Squawk-Bounce**: Delivers a floppy rubbery slap with an agonizing *BWWAAAAK!* that infects the struck NPC or prop with "rubber-chicken physics" for 5s—making them wildly elastic so every wall, car, or pedestrian they bounce off emits another pitched rubber-chicken scream and pinball rebound.
- **Passive**: Sprinting and jumping make the bright yellow chicken flop absurdly in your paw with soft pocket squeaks.
- **Why Kids & Adults Love It**: Kids lose their minds at the echoing symphony of bouncing rubber-chicken screams, while adults manufacture ridiculous pinball chains down narrow Midtown alleys.
- **3D Preview Beat**: Ferret squeezes the rubber chicken's belly, triggering a wide-beaked *BWWAAAAK!* so loud the ferret's own ears blow backward.

#### #77 — Giant #1 Foam Finger (`Hand`)
- **Tagline**: *Crowd goes wild, target goes orbital.*
- **Active `[V]` — Jumbotron Mega-Poke**: Winds up the oversized stadium foam hand for a hilarious exaggerated index-finger *BOINK!* punt that blasts one targeted NPC, prop, or vehicle horizontally like a cartoon home run while stadium airhorns and roaring cheers erupt as it pinballs across the landmark.
- **Passive**: Standing near NPCs makes them notice the giant #1 hand, pause, and sheepishly wave back as if they're on a stadium jumbotron.
- **Why Kids & Adults Love It**: Kids crack up poking entire cars into next Tuesday with a giant foam finger, and adults adore the razor-sharp comedy timing of a gentle point turning into a home-run launch.
- **3D Preview Beat**: Ferret waves the giant foam finger left-right to an imaginary stadium wave, then leans in to give the camera lens a cheeky giant *BOINK!*

---

## Part 4 — Everyday Adult Satire, Island Life & Weird Ferret Mischief (`#78–#100`)

*23 brand-new wearables (**4 Head, 5 Face, 4 Back, 5 Paws, 5 Hand**) roasting modern island life, HOA bureaucracy, retail pain, Dad energy, and authentic real-world ferret crimes.*

### Head (`#78–#81`)

#### #78 — Wi-Fi Router Crown (`Head`)
- **Tagline**: *Full bars, zero spatial awareness.*
- **Active `[V]` — Buffering Dead-Zone**: Blasts a flickering "NO SIGNAL" pulse across 12m; nearby NPCs whip out glowing phones, hold them high overhead, and spin blindly in frantic 360° loops chasing one bar—stumbling off curbs, into fountains, and crashing into each other in ragdoll pileups.
- **Passive**: Oblivious phone-staring NPCs loosely drift after your blinking crown bars without aggro, while nearby electronics and vending props hum and rattle as you sprint past.
- **Why Kids & Adults Love It**: Kids cackle watching whole crowds walk face-first into lampposts and fountains, while adults painfully recognize the universal zombie-dance of hunting for reception.
- **3D Preview Beat**: Four router antennas twirl like radar dishes as the holographic signal drops to one red bar and a studio dummy faceplants lunging for reception.

#### #79 — Tinfoil Conspiracy Hat (`Head`)
- **Tagline**: *I told the HOA about the lights!*
- **Active `[V]` — Abduction Hotline**: Warbles a theremin ping that summons a cheeky miniature neon saucer overhead; its green tractor-beam slurps up to 4 nearby NPCs or chickens into its hatch for 1.5s, slaps tiny shiny tinfoil hats onto their heads inside, and spits them spinning back onto the street alongside a bonus drop of 3 bouncing plastic lawn flamingos.
- **Passive**: Immune to NPC shove-backs and distraction interrupts (you are "off the grid"), with shiny foil-crinkle sparks deflecting off your spire on collision.
- **Why Kids & Adults Love It**: Kids shriek with glee watching tourists pop back out of a silly saucer wearing matching foil hats in a rain of flamingos, while adults love the backyard conspiracy-theorist punchline.
- **3D Preview Beat**: The coat-hanger foil spire twangs like a tuning fork as a tiny glowing saucer zips above the turntable, beams up a rubber chicken, and drops it back wearing a tiny foil cone.

#### #80 — Mime Beret (`Head`)
- **Tagline**: *Unlicensed street performance.*
- **Active `[V]` — Invisible Mime Box**: Pats down a completely transparent, shimmering-edge 60 Hz Jolt glass enclosure (a 3m cube around a targeted NPC/crowd, or a sudden 4m invisible windshield across a road, up to 2 active for 8s); trapped NPCs frantically press both palms against thin air while zooming cars and BMX riders slam into the invisible box with dramatic rebound splats.
- **Passive**: Completely silent footsteps (NPCs don't notice you sneaking up behind them) plus a springy theatrical bounce whenever you bonk into real walls.
- **Why Kids & Adults Love It**: Kids adore trapping joggers in invisible glass boxes and causing invisible-wall bumper-car chaos, while adults relish weaponizing the world's most eye-roll-inducing street-performer cliché.
- **3D Preview Beat**: The ferret earnestly pats an invisible glass box around itself, then leans casually on thin air as a tossed crate ricochets straight off empty space.

#### #81 — Traffic Warden Cap (`Head`)
- **Tagline**: *Peak meter-maid authority.*
- **Active `[V]` — All-Way Gridlock**: Blows a piercing double-whistle and flashes a giant holographic STOP/GO paddle wave; nearby vehicles slam emergency brakes into fishtailing accordion fender-benders before chaotically lurching stop-and-go while crossing NPCs freeze mid-stride and tip over.
- **Passive**: Road vehicles comically swerve or slam brakes to yield to you, and you gain +15% sprint speed on paved streets and Metro Skybridge Plaza.
- **Why Kids & Adults Love It**: Kids love turning calm island avenues into instant bumper-car comedy with one button, while adults savor the petty catharsis of power-tripping traffic enforcement.
- **3D Preview Beat**: The cap's amber hazard light flashes as the ferret snaps a crisp salute and flips a holographic STOP sign, making a toy coupe screech into a nose-stand.

### Face (`#82–#86`)

#### #82 — Bed-Sheet Ghost Mask (`Face`)
- **Tagline**: *Zero-budget Halloween, maximum haunt.*
- **Active `[V]` — Budget Poltergeist**: Lets out a wobbly *WOOOOO-OOOOO!* bedsheet shiver that "haunts" up to 6 nearby inanimate world props (trash cans, park chairs, bikes, crates, lawn flamingos) for 5s—sprouting googly cartoon ghost-eyes on them as they rattle wildly and autonomously hop-chase the nearest screaming NPCs like a cheesy B-movie haunted house.
- **Passive**: Sneaking close behind an unsuspecting NPC lets out a sudden *"BOO!"* whisper that makes them leap straight upward and drop whatever prop they are carrying.
- **Why Kids & Adults Love It**: Kids giggle nonstop watching possessed park benches and trash cans hop-chase terrified tourists down the street, while adults adore the scrappy scissor-cut bedsheet costume gag (especially with hats stacked on top!).
- **3D Preview Beat**: The scissor-cut cotton sheet billows dramatically with a wobbly *WOOOOO!* as two studio crates sprout glowing cartoon eyes and chase a panicking dummy off the turntable.

#### #83 — Red-Dot Cat-Eye Specs (`Face`)
- **Tagline**: *Resistance is futile (especially for chickens).*
- **Active `[V]` — Unstoppable Red Dot**: Projects a twitching crimson keychain-laser dot onto whatever ground spot, wall, car hood, or NPC forehead you aim at for 5s; every chicken and strangely suggestible NPC within 16m drops everything and belly-flops full-speed onto the dot in rolling ragdoll dogpiles.
- **Passive**: Chickens within 10m nervously twitch-track your gaze, and your ferret pounce lunge gains +20% target-tracking snap.
- **Why Kids & Adults Love It**: Kids howl laughing as ten tourists and five chickens dive-tackle a moving car hood chasing one tiny dot, while adults immediately recognize every pet owner's favorite laser-pointer prank.
- **3D Preview Beat**: A jittery red dot zips across the turntable floor while the ferret's head snaps side-to-side tracking it right before a studio chicken dives headlong onto the spot.

#### #84 — Snooze Sleep Mask (`Face`)
- **Tagline**: *Just five more minutes (for everyone).*
- **Active `[V]` — Five-More-Minutes Alarm**: Chimes a soothing lullaby pulse that drops NPCs within 10m into standing-then-collapsing ragdoll naps with floating *"Zzz"* bubbles for 3.5s—until the forehead twin-bell alarm violently *RRRRING!*s and rockets every snoozing NPC skyward in a synchronized startled flail.
- **Passive**: Voluntarily flopping into ragdoll charges a cozy "Well-Rested" spring bonus that boosts your next jump +25% higher with a cheerful yawn puff.
- **Why Kids & Adults Love It**: Kids crack up watching whole crowds snooze-collapse in heaps and spring into orbit at the bell, while tired adults deeply feel the brutal comedy of the snooze button.
- **3D Preview Beat**: The ferret dozes upright under a puffy pastel sleep mask with floating Zzzs until the tiny twin bells clatter furiously, jolting it three feet into the air.

#### #85 — Influencer Ring-Light Shades (`Face`)
- **Tagline**: *Hold that pose, lighting's peak.*
- **Active `[V]` — Viral Freeze-Frame**: Fires a dazzling LED ring-light camera flash cone that snaps every NPC inside into rigid, dramatic influencer poses (duck-face leans, peace signs, wobbly one-leg yoga planks) with stiff locked joints for 4.5s—turning them into live-physics mannequins you can bowling-topple like dominoes.
- **Passive**: Midair stunts and multi-prop combos trigger paparazzi camera flashes around you and extend your Mayhem combo timer by +20%.
- **Why Kids & Adults Love It**: Kids love freezing tourists into goofy leaning statues and knocking the whole row down, while adults roast the spot-on parody of landmark selfie culture at the City Art Museum and Carnival Pier.
- **3D Preview Beat**: The star-shaped ring-light flares with a crisp shutter *CLICK!*, snapping two studio dummies into absurd peace-sign leans before they stiffly tip over sideways.

#### #86 — HOA Reading Glasses (`Face`)
- **Tagline**: *Your lawn is 2mm over regulation.*
- **Active `[V]` — Violation Citation Volley**: Squints fiercely down the snout and rapid-fires heavy neon-orange *"VIOLATION!"* fine notices that plaster onto NPCs, vehicles, and props; each sticker adds comedic dead-weight mass—3 citations crush NPCs into sluggish waddles or press car noses scraping sparks across asphalt.
- **Passive**: Staring directly at nearby NPCs makes them nervously check their pockets and back away, while wrecking suburban mailboxes, hedges, and lawn ornaments scores +25% bonus Mayhem.
- **Why Kids & Adults Love It**: Kids laugh plastering glowing orange stickers onto cars and people until they sink under the weight, while adults relish turning suburban HOA bureaucracy into pure slapstick.
- **3D Preview Beat**: The beaded-chain spectacles slide down the ferret's snout with a stern glare as three giant orange citation stickers slap onto a toy mailbox until it groans flat.

### Back (`#87–#90`)

#### #87 — Espresso IV Pack (`Back`)
- **Tagline**: *Six shots before 8 AM.*
- **Active `[V]` — Triple-Shot Overcaffeinate**: Releases a pressurized aromatic steam-cloud hiss that hyper-caffeinates you and every NPC/chicken within 9m for 5s—everyone vibrates wildly, sprints at 2.2× frantic speed, and ricochets off benches, walls, and each other like hyperactive human pinballs.
- **Passive**: Permanent +18% movement acceleration, subtle caffeinated idle shiver, and 15% faster cooldown recovery across all equipped wearables.
- **Why Kids & Adults Love It**: Kids lose it watching a calm Peri-Urban Food Truck Park turn into vibrating people bouncing off umbrellas, while adults nod knowingly over their third morning iced latte.
- **3D Preview Beat**: The mini chrome carafe bubbles violently and spits twin steam jets as the ferret vibrates in place at 60 Hz before hovering an inch off the turntable from sheer jitter.

#### #88 — Ferret Sock-Thief Cape (`Back`)
- **Tagline**: *Every missing left sock on the island.*
- **Active `[V]` — Barefoot Shoe-Heist**: Surges forward in a cheeky low ferret heist that **literally strips the shoes, hats, and held props right off up to 4 NPCs in one pass**, leaving furious shoeless citizens hopping after you in mismatched striped socks while your argyle cape dumps a tumbling laundry-pile burrow trap that tangles pursuers feet-first!
- **Passive**: Delivering stolen loot or stray clutter to any of the island's 33 Hoard Dens awards +35% bonus Mayhem, and mismatched argyle socks flutter comically behind every sprint.
- **Why Kids & Adults Love It**: Kids howl watching dignified citizens hop furiously down the pier in mismatched socks chasing a caped bandit, while adults—especially real ferret owners—crack up at authentic ferret shoe-and-sock kleptomania.
- **3D Preview Beat**: The mismatched-sock cape billows heroically as the ferret zips past a studio dummy, yanks both its sneakers cleanly off its feet, and tumbles proudly into a sock pile.

#### #89 — Vending Machine Backpack (`Back`)
- **Tagline**: *Exact change only (or else).*
- **Active `[V]` — Exact-Change Sky-Drop**: Summons a towering 180 kg rattling **Mystery Vending Machine** 5m directly above your aim point that plummets down with a classic cartoon *WHISTLE—CLANG!*—flattening vehicles, benches, or crowds underneath before its jammed glass door springs open to spill bouncy snack bags and clattering coins, leaving up to 2 heavy machines on the street for 10s as pushable tipping barricades.
- **Passive**: Chunky sheet-metal pack armor adds +20% momentum on body-slams and plays a cheerful coin-return clink on every Chaos combo milestone.
- **Why Kids & Adults Love It**: Kids lose their minds dropping giant Looney Tunes vending machines from the sky onto passing cars and crowds, while adults relish the ultimate petty victory over every jammed snack coil in history.
- **3D Preview Beat**: The miniature vending backpack blinks *"EXACT CHANGE"*, clicks once, and a towering studio vending machine drops straight onto the test dummy behind the smug ferret with a resonant *CLANG!*

#### #90 — Velvet-Rope VIP Belt (`Back`)
- **Tagline**: *Sorry pal, you're not on the list.*
- **Active `[V]` — Instant Queue Barrier**: Drops two bouncing brass stanchion posts linked by a taut elastic crimson velvet rope across 5m (up to 2 active); nearby NPCs feel an irresistible compulsion to stop everything and form a neat single-file line behind the rope—lined up perfectly to bowl over like dominoes, while props trampoline off the elastic cord.
- **Passive**: Crowded NPCs part respectfully like you're a celebrity bouncer as you stroll past, giving you clean runway space for big leaps.
- **Why Kids & Adults Love It**: Kids love tricking crowds into forming neat lines just to tackle the whole queue down in one chain reaction, while adults snicker at humanity's helpless obedience to any velvet rope.
- **3D Preview Beat**: Two mini brass posts pop up beside the ferret with a taut crimson cord; the ferret smugly unhooks one end, snaps it back, and slingshots a studio crate clear off the turntable.

### Paws (`#91–#95`)

#### #91 — Dual Roomba Paws (`Paws`)
- **Tagline**: *Bump, pivot, repeat at 3 AM.*
- **Active `[V]` — Autonomous Bump-Turbo**: Locks into relentless 4.5s robot-vacuum cruise at high speed; every bump against a wall, curb, car tire, or NPC shin punts the obstacle sideways with a cheerful chime and instantaneously pivots you 110° at full velocity to ricochet straight into the next target.
- **Passive**: Automatically vacuums tiny ground litter and confetti into a swirling dust puff for bonus Mayhem trickle, with crisp zero-radius 360° pivot steering.
- **Why Kids & Adults Love It**: Kids howl watching their ferret surf robot vacuums pinballing endlessly across cul-de-sacs and galleries, while adults recognize the iconic internet joy of a pet riding a Roomba.
- **3D Preview Beat**: Two glossy mini Roombas glide the ferret in a tight square on the studio floor, cheerfully *boop*-pivoting 90° every time their bumpers tap an invisible edge.

#### #92 — Dad Socks-and-Sandals (`Paws`)
- **Tagline**: *Peak comfort, zero regrets.*
- **Active `[V]` — Lawn-Pride Power Stride**: Plants your high-socked velcro sandals with thunderous suburban authority, unleashing a crisp mowed-stripe grass-and-dust shockwave that launches cluttered props into two absurdly neat parallel rows while hitting nearby NPCs with second-hand cringe recoil—making them cover their eyes and stumble backward into ragdoll tumbles.
- **Passive**: Legendary Dad traction grants 100% immunity to slips (Banana Peel traps, slick docks, steep hills) plus +25% stability when carrying props or riding BMX.
- **Why Kids & Adults Love It**: Kids love stomping crowds with chunky sandals that send everyone reeling backward in horror, while adults instantly lose it at the supreme suburban Dad footwear felony.
- **3D Preview Beat**: The ferret proudly thrusts one ribbed-socked sandal toward the camera, snaps the velcro strap shut with a loud *RRRIP*, and strikes a proud hands-on-hips backyard pose.

#### #93 — Wet-Cement Work Boots (`Paws`)
- **Tagline**: *Sign says "Do Not Step"—irresistible.*
- **Active `[V]` — Quick-Dry Sidewalk Trap**: Stomps out a 4.5m puddle of wet gray concrete for 6s; any NPC, chicken, or bike crossing it gets bulky quick-dried concrete blocks cast around their feet, anchoring their ankles so they wobble wildly and timber-topple straight onto their faces.
- **Passive**: Leaves comical miniature ferret pawprints across sidewalks and plazas for 10s, and steel-toed boot mass boosts prop-kick distance by +30%.
- **Why Kids & Adults Love It**: Kids giggle watching stiff concrete-shoed tourists wobble and faceplant like wooden bowling pins, while adults smile at finally acting on the universal wet-sidewalk intrusive thought.
- **3D Preview Beat**: Wet gray concrete splashes off the chunky boots as the ferret trots happily across a fresh slab, leaving proud little pawprints right beside a tiny *"WET CEMENT"* sign.

#### #94 — Potted-Plant Digging Paws (`Paws`)
- **Tagline**: *No houseplant survives un-excavated.*
- **Active `[V]` — Frenzied Ferret Excavation**: Digs your floral gardening-glove claws into the ground and frantically kicks a rapid-fire rear rooster-tail of heavy dirt clods, mulch, and surprise buried junk (old boots, lost keys, mini garden gnomes) backward at 20 m/s for 2.5s—blasting chasing NPCs tumbling behind you while scooting you forward like a furry backhoe.
- **Passive**: Pouncing on grass, beach sand, flowerbeds, or Botanical Garden dirt pops out bonus shiny clutter props for extra Mayhem points.
- **Why Kids & Adults Love It**: Kids cackle firing a chaotic dirt-and-gnome machine-gun out behind their ferret, while adults (and every single ferret owner!) laugh at the #1 real-life houseplant crime.
- **3D Preview Beat**: Wearing tiny floral garden booties, the ferret furiously back-kicks a triumphant arc of potting soil and one startled plastic garden gnome straight out of a studio terracotta pot.

#### #95 — Shoelace-Bandit Sneakers (`Paws`)
- **Tagline**: *Double-knotted chaos.*
- **Active `[V]` — Double-Knot Own-Laces**: Zips in a lightning blur through crowds within 8m, tying every passing NPC's *own left and right shoelaces together* in oversized glowing neon bows for 6s—turning the entire plaza into a frantic potato-sack bunny-hop stampede as locked-ankle citizens bounce into cascading domino faceplants!
- **Passive**: +12% sneaky sprint speed, and weaving closely between a standing NPC's legs automatically trips them flat with a cheeky squeak.
- **Why Kids & Adults Love It**: Kids collapse laughing watching an entire street of adults forced into frantic bunny-hop sack-races, while adults grin at classic childhood prank mischief meets real ferret shoelace obsession.
- **3D Preview Beat**: Oversized untied sneakers trail glowing neon aglets as the ferret zips between a studio dummy's boots, snaps a giant bow tight, and watches it hop comically into a faceplant.

### Hand (`#96–#100`)

#### #96 — Dad BBQ Tongs (`Hand`)
- **Tagline**: *Mandatory double-click before use.*
- **Active `[V]` — Click-Click Burger Flip**: Snaps two loud metallic *CLACK-CLACK!* test clicks (startling nearby chickens), then clamps onto the nearest NPC, prop, or park bench and flips them high into the air in a sizzling 720° burger-patty somersault with grill-smoke puffs.
- **Passive**: Grabbed props trail light BBQ smoke while carried, and test-clicking `[V]` on empty air still grants a proud morale-boost mini-hop.
- **Why Kids & Adults Love It**: Kids laugh tears flipping grown islanders skyward like giant sizzling pancakes, while adults crack up at the sacred universal law of always clicking BBQ tongs twice first.
- **3D Preview Beat**: The ferret enthusiastically *CLACK-CLACK*s oversized steel tongs twice at the camera, then nonchalantly flips a floating studio burger prop into a crispy triple backflip.

#### #97 — Bluetooth Karaoke Mic (`Hand`)
- **Tagline**: *Uninvited 11 PM power ballad.*
- **Active `[V]` — Auto-Tuned Power Ballad**: Launches a 3.5s walking diva performance belting a gloriously warbling, heavily auto-tuned ferret ballad (`DOO-OOO-OOOK!`) radiating rhythmic 360° neon musical rings—shattering fragile glass props, setting off every nearby car alarm so parked vehicles bounce on their suspension to the beat, and sending NPCs fleeing backward clutching both ears.
- **Passive**: Every ferret dook gets harmonized through sparkly pop auto-tune, and idle nearby NPCs awkwardly clap off-beat to your antics.
- **Why Kids & Adults Love It**: Kids giggle uncontrollably at an auto-tuned singing ferret making whole parking lots bounce with car alarms, while adults suffer hilarious flashbacks to loud late-night karaoke.
- **3D Preview Beat**: The rose-gold disco-ball mic strobes rainbow LEDs as the ferret leans back belting a dramatic diva note that rattles two studio glass vases clean off the turntable.

#### #98 — Tax-Audit Briefcase (`Hand`)
- **Tagline**: *Please provide receipts from 2019.*
- **Active `[V]` — Asset Seizure Slam**: Swings the heavy brass-latched briefcase in a booming red-stamped *"AUDITED — SEIZED!"* shockwave across 7m—snapping chunky yellow wheel-boots onto nearby vehicles (causing furious fishtailing horn-blasting lockups!), erupting 80 fluttering tax forms into the air, and shaking a glittering bonus-Mayhem shower of seized coins and loose props out of every audited NPC and street kiosk.
- **Passive**: Sprinting trails frantic flying spreadsheets behind you, and bonking city NPCs or kiosks showers extra loose paperwork for bonus Mayhem points.
- **Why Kids & Adults Love It**: Kids adore wheel-booting zooming island cars into shrieking spins while coins rain everywhere, while adults feel every tax-season nightmare gloriously weaponized.
- **3D Preview Beat**: The battered leather briefcase stamps a glowing red *"SEIZED!"* seal across a studio toy car, locking a chunky yellow boot onto its tire as fluttering tax forms rain around the smug ferret.

#### #99 — Endless Pharmacy Receipt (`Hand`)
- **Tagline**: *You only bought one pack of gum.*
- **Active `[V]` — 10-Meter Coupon Whip**: Cracks an impossibly long, coupon-covered thermal receipt ribbon in a sweeping 10m rhythmic-gymnastics arc that snaps distant NPCs and props off-balance, then drapes the endlessly unspooling banner onto passing cars or crowds so it flaps furiously behind traffic dragging clutter like runaway wedding streamers.
- **Passive**: A live 60 Hz fluttering paper receipt ribbon dynamically trails from your paw as you sprint, jump, or ride BMX, cheekily slapping passing props for micro-combos.
- **Why Kids & Adults Love It**: Kids love cracking a ridiculous giant gymnastic paper whip onto zooming cars, while every adult instantly loses it at the notorious six-foot pharmacy receipt joke.
- **3D Preview Beat**: The ferret twirls in a graceful rhythmic-gymnastics spin as an absurdly endless receipt ribbon unspools off the turntable, wrapping a studio traffic cone head-to-toe.

#### #100 — Self-Checkout Scanner (`Hand`)
- **Tagline**: *UNEXPECTED ITEM IN BAGGING AREA!*
- **Active `[V]` — Unexpected Item Eject**: Sweeps a rapid-fire crimson barcode laser across nearby props, NPCs, or cars—each *"BEEP!"* barks a stern robotic *"UNEXPECTED ITEM IN BAGGING AREA!"* alert and pops a flashing red holographic scale underneath that staccato-catapults up to 4 scanned targets skyward in rhythmic popcorn bursts.
- **Passive**: Aiming near world props displays cheeky floating satire price tags (`$499.99 Artisanal Trash Can`, `$0.02 Tourist`) and boosts throw knockback on scanned objects by +15%.
- **Why Kids & Adults Love It**: Kids cackle rapid-beeping benches, crates, and tourists into orbit like giant groceries, while every adult has been personally victimized by a furious self-checkout machine.
- **3D Preview Beat**: The beige scanner gun fires three crisp crimson *"BEEP-BEEP-BEEP!"* lines at a studio plush crate, flashing red before launching it straight up out of frame with an angry chime.

---

## Part 5 — Top 10 Laugh-Out-Loud 5-Slot Combos

Every loadout below fills all 5 exclusive Wardrobe slots (**1 Head + 1 Face + 1 Back + 1 Paws + 1 Hand**), mixing classic implemented gear (`#1–#30`) with new catalog concepts (`#31–#100`) to tear through Frizzy Foe's 33 island landmarks.

### 1. The Suburban HOA Nightmare
- **Best Landmarks**: *Cul-de-Sacs & Pools* • *Strip Mall*
- **Loadout**: `#81 Traffic Warden Cap` (`Head`) + `#86 HOA Reading Glasses` (`Face`) + `#90 Velvet-Rope VIP Belt` (`Back`) + `#92 Dad Socks-and-Sandals` (`Paws`) + `#96 Dad BBQ Tongs` (`Hand`)
- **The Chaos Loop**: Freeze passing SUVs in a screeching accordion pileup (`#81`), weigh down every sagging hood with glowing orange HOA citations (`#86`), drop a velvet rope so bewildered neighbors form a polite single-file line (`#90`), power-stride the yard furniture into neat mowed stripes (`#92`), and *CLACK-CLACK!* burger-flip the whole compliant queue straight into the backyard swimming pool (`#96`).

### 2. The Inception Street-Curling Highway
- **Best Landmarks**: *Metro Skybridge Plaza & Helipad* • *City Art Museum*
- **Loadout**: `#27 Bowling Helmet` (`Head`) + `#36 Cryo-Breath Mask` (`Face`) + `#43 Kinetic Jump-Pad Dispenser` (`Back`) + `#46 Horizon-Flipper Paws` (`Paws`) + `#51 Wormhole Portal Wand` (`Hand`)
- **The Chaos Loop**: Freeze a crowd of museumgoers into sleek sliding ice cubes (`#36`), pop an Orange wormhole at the foot of the City Art Museum steps and a Teal exit pointed straight down Metro Skybridge (`#51`), tilt street gravity 90° sideways (`#46`), drop a corner bounce pad (`#43`), and curl into a turbo Ferret Strike (`#27`) surfing an infinite horizontal ice-cube avalanche.

### 3. The Looney Tunes Fairground Meltdown
- **Best Landmarks**: *Country Fairground & Tractor Pull* • *Carnival Pier*
- **Loadout**: `#56 Fiesta Piñata Sombrero` (`Head`) + `#61 Party-Blower Kazoo Mask` (`Face`) + `#65 Carnival Popcorn Kettle Pack` (`Back`) + `#70 Jack-in-the-Box Spring Clogs` (`Paws`) + `#76 Screaming Rubber Chicken` (`Hand`)
- **The Chaos Loop**: Burst 18 jawbreakers to bait the whole fairground into a rugby pileup (`#56`), hide inside your jingling Jack-in-the-Box right beside the scrum (`#70`) as bouncing popcorn kernels begin popping underneath (`#65`), erupt upward launching everyone sky-high, snipe stragglers with a 4.5m tickle-feather (`#61`), and infect the center of the crowd with contagious Screaming Rubber Chicken rebounds (`#76`).

### 4. Godzilla vs. The 200-Kilogram Chickens
- **Best Landmarks**: *Apple Orchard & Farm Market* • *Red Barn & Windmill*
- **Loadout**: `#31 Ferretzilla Hood` (`Head`) + `#39 Mass-Scrambler Monocle` (`Face`) + `#44 Pocket-Void Gulp Pack` (`Back`) + `#50 Tectonic Pillar Greaves` (`Paws`) + `#73 Helium Balloon Bunch` (`Hand`)
- **The Chaos Loop**: Invert Jolt masses (`#39`) so farm tractors weigh ounces while apples and chickens weigh 200 kg, inhale 10 anvil-heavy apples into your Pocket-Void (`#44`), tie 4 helium balloons onto a featherlight pickup truck so it floats over the Red Barn (`#73`), erupt a stone launch ramp (`#50`), and grow to 4.5× Ferretzilla scale (`#31`) to supernova-belch 200 kg apples through floating barnyard traffic.

### 5. The 3 AM Retail & Commuter Meltdown
- **Best Landmarks**: *Strip Mall* • *Midtown Street Market & Arcade*
- **Loadout**: `#78 Wi-Fi Router Crown` (`Head`) + `#85 Influencer Ring-Light Shades` (`Face`) + `#89 Vending Machine Backpack` (`Back`) + `#91 Dual Roomba Paws` (`Paws`) + `#100 Self-Checkout Scanner` (`Hand`)
- **The Chaos Loop**: Kill the Strip Mall Wi-Fi (`#78`) so shoppers spin blindly chasing one bar, flash-freeze the wobbliest selfie poses into stiff mannequins (`#85`), rapid-beep four frozen tourists skyward as unexpected bagging-area items (`#100`), call an ACME vending machine straight from the sky onto their landing spot (`#89`), and engage autonomous Roomba bump-turbo (`#91`) to pinball down the arcade aisle.

### 6. The Time-Stop Trickshot Showstopper
- **Best Landmarks**: *Historic Clock Tower Plaza* • *Fountain Square*
- **Loadout**: `#33 Shadow-Dook Headband` (`Head`) + `#21 Chrono Goggles` (`Face`) + `#41 Recall-Loop Thruster` (`Back`) + `#47 Mach-Blur Speedster Sneakers` (`Paws`) + `#22 Chrono Stopwatch` (`Hand`)
- **The Chaos Loop**: Freeze Historic Clock Tower Plaza dead (`#22`), poof out 4 shadow-clones (`#33`), sprint a Mach-Blur circle around the belfry stacking dozens of queued hits (`#47`), flip into 0.22× Bullet Time (`#21`) the moment time resumes to watch the whole plaza explode outward in cinematic slow-motion, then VHS-rewind straight back to the fountain edge (`#41`) before the flying benches land.

### 7. The Ferret Klepto Houseguest
- **Best Landmarks**: *Botanical Garden & Conservatory* • *Wilderness Lodge & Trailhead*
- **Loadout**: `#58 Buzzing Beehive Wig` (`Head`) + `#83 Red-Dot Cat-Eye Specs` (`Face`) + `#88 Ferret Sock-Thief Cape` (`Back`) + `#94 Potted-Plant Digging Paws` (`Paws`) + `#99 Endless Pharmacy Receipt` (`Hand`)
- **The Chaos Loop**: Aim the irresistible red laser dot directly onto the conservatory's prized flowerbeds (`#83`), frantically back-kick dirt clods and buried garden gnomes into the dogpiled tourists (`#94`), strip all their sneakers and sunhats in a Sock-Thief heist (`#88`), flick a honey glob onto the angriest shoeless visitor (`#58`), and drape a 10-meter pharmacy receipt streamer onto their fleeing vehicle (`#99`).

### 8. The Boardwalk Sticky-Chaos Avalanche
- **Best Landmarks**: *Boardwalk Marina* • *Waterfront Promenade & Seafood Market* • *Aquarium & Marine Center*
- **Loadout**: `#57 Toy Train Conductor Cap` (`Head`) + `#59 Bubble-Wand Snout Ring` (`Face`) + `#13 Rubber Duck Floatie` (`Back`) + `#69 Plush Shark-Chomp Slippers` (`Paws`) + `#74 Cotton-Candy Katamari Cone` (`Hand`)
- **The Chaos Loop**: Whistle up a 5-person Conga Express down the Seafood Market (`#57`), roll up fish crates, cones, and tourists into a giant sticky Cotton-Candy Katamari snowball (`#74`), trap escaping cyclists inside merging zorbing soap-bubbles (`#59`), ankle-chomp a dockside jogger into the bay (`#69`), and Mega-Bounce cleanly across the marina surf in your Rubber Duck Floatie (`#13`).

### 9. The Comic-Book Skybridge Sandbox
- **Best Landmarks**: *Metro Skybridge Plaza & Helipad* • *Planetarium & Science Center* • *Suburban Skate Park & Splash Pad*
- **Loadout**: `#34 Tesla Static Helmet` (`Head`) + `#37 Quantum Swap-Shades` (`Face`) + `#42 Elastic-Noodle Rig` (`Back`) + `#45 Mag-Cling Wall-Walkers` (`Paws`) + `#53 Hyper-Winch Coupler` (`Hand`)
- **The Chaos Loop**: Trotting upside-down underneath Metro Skybridge (`#45`), plasma-winch two delivery vans to overhead beams (`#53`), stretch-slingshot yourself off the Planetarium dome (`#42`) while charging full dandelion static fur (`#34`), momentum-swap mid-dive with an unsuspecting bystander (`#37`), and touch down with an 8-target chain-lightning hair-frizz zap.

### 10. The Late-Night Chaos Diva
- **Best Landmarks**: *Peri-Urban Food Truck Park* • *Heritage Park & Amphitheater* • *Fountain Square*
- **Loadout**: `#25 Disco Afro` (`Head`) + `#84 Snooze Sleep Mask` (`Face`) + `#87 Espresso IV Pack` (`Back`) + `#95 Shoelace-Bandit Sneakers` (`Paws`) + `#97 Bluetooth Karaoke Mic` (`Hand`)
- **The Chaos Loop**: Lull the entire Heritage Amphitheater crowd into peaceful standing naps (`#84`), zip through double-knotting every sleeper's shoelaces together (`#95`), wake everyone with the twin-bell alarm straight into a triple-shot Espresso cloud (`#87`) and rainbow Disco groove (`#25`), and belt a shattering auto-tuned 11 PM power ballad (`#97`) as shoelace-tied, overcaffeinated dancers bunny-hop into bouncing alarmed food trucks.
