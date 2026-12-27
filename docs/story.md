# Frizzy Foe — Story Bible: The Great Un-Sorting

Canonical narrative blueprint for **Frizzy Foe**, turning the `4.0 × 2.2 km` master island (Godot `4.8` Forward+, Jolt Physics `60 Hz`, Rust GDExtension) into four standalone Saturday-morning slapstick episodes that secretly build toward one Pixar-grade gut-punch inside the **Observation Dome**.

> **Source grounding & scope:** Grounded against live Rust registries (`rust/src/world/landmarks.rs`, `rust/src/world/caves/registry.rs`, `rust/src/world/map/networks.rs`, `rust/src/world/builders/`, `rust/src/physics/`, `rust/src/game/`, `rust/src/player/gear/`) and sibling docs ([map-development-plan.md](./map-development-plan.md), [wearables-100-catalog.md](./wearables-100-catalog.md)). No prior story/lore files exist in the repository. Live code remains the source of truth wherever prose drifts — see §6 for the wearable-count doc drift flag and the split between in-engine systems and new story hooks.

---

## 1. Executive Summary & Core Hook

### The Great Un-Sorting

Every biome pair plays like a self-contained, cartoon-physics episode where a goofy noodle ferret wrecks some overly polite pocket of *"order"* with a soup ladle and a rattling red jetpack—stealing one locked **"Shiny"** per episode to pile inside secret hoard dens. All game, you look like a petty little gremlin hoarding random trash while an exhausted adult over the PA tries to keep the island from falling apart.

At the climax inside the **Megalopolis Observation Dome**, the punchline flips upside down in mid-air:

1. **Your "selfish" hoarding wasn't random.** Every piece of junk you dragged home across the island—the rusty soup ladle, the cracked teacup, the old photo, the glowing kid's trophy—belongs to the **Founder's forgotten childhood** on the Frontier side of the island.
2. **The "villain" isn't evil.** They're grieving the island growing up. Terrified of things breaking or hurting again, they built **The Tidy Corporation** to smooth out every quirk and freeze the whole island behind glass—accidentally turning home into somewhere quiet, flat, and lonely.

### Core Thematic Clashes

| Act | Primary Clash | What the Player Feels |
| :--- | :--- | :--- |
| **Episodes 1–4** | **Madness & Order** / **Silly & Sad** | Laugh-out-loud physics sabotage against overly tidy rules, brushed with faint lonely cracks in the PA voice and locked-up keepsakes. |
| **Observation Dome Climax** | **Good & Evil** / **Silly & Sad** | What looked like "menace ferret vs. stern boss" (or "hero ferret vs. evil corporation") collapses mid-stunt into two old friends learning to let life be messy again. |
| **Post-Game Sandbox** | **Joyful Madness** | Zero punishment, zero lecturing—everyone cheers on the ferret's ragdoll chaos across a living, crooked, colorful island. |

### Dual-Layer Pixar Tone

- **Surface layer (for kids):** Nonstop slapstick ferret mayhem—goose-honk foghorns, flamingo dominoes, lint-sneezing jetpack vents, bumper-car cleaning bots, and ragdoll physics toys requiring zero reading to enjoy.
- **Hidden heart layer (for older players & parents):** Quiet visual storytelling—a peeling gold star sticker on every prize, PA lines that drift off mid-sentence remembering an old pier, and a hoard den silhouette that clicks together into a forgotten childhood treehouse with zero lore menus.

---

## 2. World Premise, Faction & Cast Bible

### Setting Premise

The island used to be small, crooked, loud, and full of muddy puddles. As it grew into a `4.0 × 2.2 km` expanse spanning Frontier pines to Megalopolis glass towers, **The Tidy Corporation** quietly took over civic upkeep from its headquarters inside the **Observation Dome**. They don't blow things up or send out killer robots—they simply level crooked trees, pause puddles with orange cones, lock up messy toys and kid drawings, cap cul-de-sac giggles, and replace bumpy memories with sterile, pastel-clean perfection.

> **Alternate Faction Name:** *Ministry of Stillness* is tracked in [§7 Open Creative Decisions](#7-open-creative-decisions) for a slightly quieter, more poetic flavor; **The Tidy Corporation** is canonical here because pastel-corporate checklists and symmetry fines land instantly for both kids and adults.

### Cast & Faction Matrix

| Character / Force | Role & Visual Hook | Comic Engine (Slapstick) | Emotional / Heart Layer |
| :--- | :--- | :--- | :--- |
| **The Ferret** *(Protagonist)* | Springy noodle ferret wielding a soup ladle (foil to `#3 Golden Ladle`) and a rattling red jetpack (`#6 Soda Jetpack`); speaks strictly in `Dook` chirps, sniffs, and flops. | Pure impulse-driven gremlin: steals anything shiny, crinkly, or peanut-butter-scented, bonks switches with its butt, turns every chore into ragdoll pinball. | **Canonical (Option B — Childhood Kid Friend):** Used to be the Founder's pet and best friend back when the island was small. It doesn't read clues or plot revenge—it hoards by **scent and muscle memory**, dragging its favorite person's lost childhood back home without knowing why. *(See Option A alternate in §7.)* |
| **The Founder / PA Voice** *(Antagonist)* | Runs **The Tidy Corporation** from the **Observation Dome**; heard mostly as a tired, cardigan-neat voice over pastel loudspeakers until the climax. | Overly polite corporate mindfulness fused with brittle perfectionism: laminated checklists, decibel caps, straight-edge lawns, polite memos about feelings. | Grew up on the crooked Frontier side of the island. Grieving the island growing up and afraid anything messy will break or hurt again, they froze the whole world quiet, flat, and lonely behind glass. |
| **Lookout Ranger & Stray Dog** *(Ep 1: Frontier & Rural)* | Buttoned-up ranger perched in `FireLookout` with a brass foghorn and clipboard; scruffy, floppy-eared stray dog lurking past the treeline. | Ranger rings the foghorn on a painfully punctual schedule for *nobody*, logging pine needles and clouds. The dog chases echoes and drools on checklists. | The ranger isn't mean—he's lonely, waiting for a reason to stop ringing into empty mist. The stray dog is his old friend; the ferret's sabotage accidentally reunites them. |
| **HOA President & Skate-Park Kid** *(Ep 2: Suburban & Rurban)* | Sweats over lawn symmetry with a protractor, whistle, and beige clipboard; scrappy kid with loud urethane wheels, stickers, and chalk on both elbows. | President runs a deadly serious *"Perfection Contest"* spacing pink flamingos and capping chuckles. The kid just wants to ollie loudly at `SuburbanSkatePark`. | This block used to be the loudest, happiest street on the island. Forced silence isn't peace—it's just nobody laughing outside anymore. |
| **Museum Curator** *(Ep 3: Urban & Peri-Urban)* | Turtlenecked minimalist waving white gloves around blank white cubes and velvet ropes inside `CityArtMuseum`. | Treats crooked crayon lines and macaroni glitter like biohazards; hides *"flawed"* kid art in sealed vaults while lecturing nobody on *"Pure Negative Space."* | Terrified of smudges, torn edges, and messy effort—confuses empty perfection with safety. Secretly misses drawing goofy things before anyone graded them. |
| **Polite Cleaning Bots** *(Tidy Fleet / Climax)* | Round pastel-mint housekeeping drones with soft foam bumpers, little mop arms, and tiny chime voices. | Bumper-car slapstick obstacles that politely apologize *while* nudging your ragdolling ferret toward *"Zone Center"*: *"Excuse me—oop, pardon—re-centering!"* Zero lethality; wobble wildly when bonked. | Tidy care gone numb: gentle, tireless, utterly unable to cope with one crooked sock or loose crayon. |
| **The Tidy Corporation** *(Faction)* | Pastel-clean civic initiative headquartered in `ObservationDome`. Palette: mint cream, muted beige, pale lavender-grey, rounded sans-serif signs, frosted glass. | Doesn't destroy—smooths. Straightens pines, pauses puddles, confiscates crayons, seals trophies behind climate-controlled glass. | One island-sized coping mechanism: *if nobody plays with it, nothing can break.* |

---

## 3. Episodic Arc Overview

```mermaid
flowchart LR
    Ep1["Ep 1: Frontier & Rural - Foghorn Follies (Rusty Soup Ladle)"] --> Den1["Hoard Den 1/4: Stilts & Rope Ladder"]
    Den1 --> Ep2["Ep 2: Suburban & Rurban - Operation Crooked Flamingo (Cracked Teacup)"]
    Ep2 --> Den2["Hoard Den 2/4: Porch Deck & Railing"]
    Den2 --> Ep3["Ep 3: Urban & Peri-Urban - The Blank-Cube Capers (Old Photo)"]
    Ep3 --> Den3["Hoard Den 3/4: Window & Shingled Roof"]
    Den3 --> Ep4["Ep 4: Megalopolis - Schedule Off the Rails (Glowing Trophy)"]
    Ep4 --> Den4["Hoard Den 4/4: Pull-Back Reveals Miniature Frontier Treehouse"]
    Den4 --> Climax["Observation Dome Heist: Vent Dump & Skate-Ramp Glass Shatter"]
    Climax --> Post["Joyful Open Sandbox: Puddle Splashing Unpaused"]
```

### Master Episode Matrix

All **33 authored landmarks** (`6 Frontier + 6 Rural + 3 Rurban + 4 Suburban + 1 PeriUrban + 8 Urban + 5 Megalopolis`) and **12 secret sites** (`6 CaveSystem + 6 SecretArea`) map cleanly across the four episodes:

| Ep | Title & Biome Pair | Landmarks (Secrets) | Episode Local(s) | Locked Shiny & Clue | Order → Madness Shift |
| :---: | :--- | :---: | :--- | :--- | :--- |
| **1** | **Foghorn Follies** *(Frontier & Rural)* | **12** (5 secrets) | Lookout Ranger & Stray Dog | **The Rusty Soup Ladle** *(chipped gold star sticker near rim)* | Straightened pines, orange puddle cones, metronomic foghorn → crooked pines, mud puddles, goose-honk foghorn, **kazoo** & guitar. |
| **2** | **Operation Crooked Flamingo** *(Suburban & Rurban)* | **7** (2 secrets) | HOA President & Skate-Park Kid | **The Cracked Teacup** *(chipped gold star sticker by crack)* | Synced sprinklers, mirrored flamingos, silent skate park → **crooked lawn chairs**, rainbow **chalk art**, **balloons**, loud kickflips, bass & claps. |
| **3** | **The Blank-Cube Capers** *(Urban & Peri-Urban)* | **9** (2 secrets) | Museum Curator | **The Old Photo** *(chipped gold star sticker, bottom-right)* | Blank minimalist cubes, velvet ropes, hushed whispers → taped kid drawings, macaroni glitter, **chalk murals**, **tuba** bassline & whistles. |
| **4** | **Schedule Off the Rails** *(Megalopolis)* | **5** (3 secrets) | Founder *(PA Voice & Dome)* + Cleaning Bots | **The Glowing Kid's Trophy** *(chipped gold star sticker on base)* | Single-file commuters, clockwork trains, frosted Dome → looped crosswalks, **balloons**, confetti shutters, full **tuba + kazoo** celebration jam. |

> **Structural Invariant:** Episodes 1–3 can be tackled in free sandbox order, or sequentially west-to-east following the island's natural progression (`Frontier → Rural → Rurban → Suburban → Peri-Urban → Urban → Megalopolis`). Every episode delivers immediate slapstick payoff and locks in 1/4 of the Main Hoard Den silhouette—with **zero lore text boxes**.

---

## 4. Deep-Dive Episode Breakdowns

All landmark IDs, display names, `hoard_offset` coordinates, `gag_label` prompts, `quest_title` targets, secret sites, and relics below come verbatim from [`rust/src/world/landmarks.rs`](../rust/src/world/landmarks.rs) and [`rust/src/world/caves/registry.rs`](../rust/src/world/caves/registry.rs).

### Episode 1 — Frontier & Rural: *Foghorn Follies*

- **Tone & Hook:** Timber-and-pasture calm gone suspiciously crisp. Pine trees stand unnaturally perpendicular, muddy puddles wear tiny orange *"PAUSED"* cones, and a lone foghorn blasts on the minute across empty mist.
- **Silly Problem:** The lonely Lookout Ranger refuses to leave `FireLookout`'s raised `LookoutCab` (`11.0 m` deck), insisting his Tidy foghorn schedule keeps the frontier orderly—while locking a scruffy stray dog beyond the treeline fence as an *"unlisted shedding hazard."*
- **Escalation Gags:**
  1. Steal the ranger's laminated clipboard mid-tick and ragdoll down `FireLookout`'s stairs like a cafeteria tray (or vault the `LaunchTrampoline` via *Firework Frenzy*).
  2. Jam a pine cone / rubber boot into the foghorn so its solemn *BRRROOOOM* twists into a wheezing goose honk, luring the stray dog through the fence.
  3. Sabotage checklist bells and scatter chickens at `RedBarnWindmill`, roll apples across `AppleOrchardMarket`, or ring the High-Striker at `CountryFairground` to pull the ranger off-schedule into a cone-free mud puddle.
  4. Stray dog tackles the ranger into a slobbery reunion; ferret snatches the stash key straight off his bouncing lanyard.
- **Locked Shiny — *The Rusty Soup Ladle*:** Locked inside the ranger's rigid Tidy checklist stash as *"Retired Utensil / Sanitation Risk"*—a cheeky rustic foil to the `#3 Golden Ladle` wearable. Dented handle, faint soup-and-peanut-butter scent, **chipped gold star sticker peeling near the rim**.
- **Resolution & Subtext:** The foghorn quits blasting for *nobody*—now the ranger laughs throwing sticks for the dog while pines lean crooked again. *Kids:* goose-honk horn and mud belly-flop! *Adults:* why would a corporate checklist box lock away one old rusty soup ladle, and why did the ferret sniff it so gently?

| District | `LandmarkId` | Display Name | `hoard_offset` | In-Engine Gag / Quest |
| :--- | :--- | :--- | :--- | :--- |
| `Frontier` | `FireLookout` | Fire Lookout *(Ep 1 Anchor)* | `[-1.5, 11.28, -1.5]` | Trigger flare alarm & launch ramp! / *Firework Frenzy* (3) |
| `Frontier` | `PineRidgeCampground` | Pine Ridge Campground & Cabins | `[-12.0, 0.28, -8.0]` | Explode camp stoves & raid cabins! / *Cabin Chaos* (5) |
| `Frontier` | `WildernessLodge` | Wilderness Lodge & Trailhead | `[4.5, 0.28, -4.0]` | Topple trophy antlers & logs! / *Lodge Wreckage* (5) |
| `Frontier` | `HistoricCaveMine` | Historic Cave & Mine Tour | `[-2.8, 0.28, -13.5]` | Ride the sloped Mine Cart! / *Crystal Bandit* (4) |
| `Frontier` | `ScenicFallsViewpoint` | Scenic Falls Viewpoint | `[-12.0, 0.3, -10.5]` | Launch barrels off twin waterfalls! / *Barrel Plunge* (4) |
| `Frontier` | `TimberMill` | Timber Mill & Log Flume *(exp.)* | `[-8.5, 0.28, -6.5]` | Launch off the Sawmill Log Chute! / *Timber Terror* (5) |
| `Rural` | `RedBarnWindmill` | Red Barn & Windmill | `[-6.0, 5.2, -5.0]` | Scatter chickens & raid the hayloft! / *Barnyard Mayhem* (6) |
| `Rural` | `AppleOrchardMarket` | Apple Orchard & Farm Market | `[-9.0, 0.28, -7.2]` | Rollerskate through apple baskets! / *Apple Bandit* (8) |
| `Rural` | `EquestrianRanch` | Equestrian Center & Ranch | `[-8.0, 0.28, -8.5]` | Smash hurdle jumps & hay pyramids! / *Ranch Rampage* (5) |
| `Rural` | `RiverKayakPicnic` | River Kayak & Picnic Site | `[-10.0, 0.28, -5.2]` | Hijack a buoyant river kayak! / *Rapid Escape* (4) |
| `Rural` | `CoveredBridge` | Covered Bridge | `[0.0, 6.2, 2.2]` | Ambush travelers from bridge rafters! / *Bridge Gremlin* (4) |
| `Rural` | `CountryFairground` | Country Fairground & Tractor Pull *(exp.)* | `[-10.0, 0.28, -8.5]` | Ring the High-Striker & bounce on hay! / *Blue Ribbon Bandit* (6) |

- **Secret Sites & Relics (5):** `Whispering Crystal Caverns` (`Frontier`, *CrystalMine* → **Prism Ferret Idol**), `Twin Falls Grotto` (`Frontier`, *WaterfallGrotto* → **Cascade Shell Relic**), `Alpine Tarn Shrine` (`Frontier`, *AncientVault* → **Tarn Pilgrim Charm**), `Bluff Hollow Smuggler Den` (`Rural`, *SmugglerDen* → **Cider Baron Medallion**), `Orchard Root Cellar` (`Rural`, *SmugglerDen* → **Golden Apple Core**).
- **Signature Props, Vehicles & Wearables:** `Apple`, `AppleBasket`, `CiderBarrel`, `HayBale`, `MilkCan`, `Pumpkin`, `LogBundle`, `PicnicBasket`; `MineCart`, `RiverKayak`, `Tractor`, `RedVintagePickup`, `CamperVan`, plus Trick Scooter & BMX pair at `AppleOrchardMarket` (near the 12-vehicle Showcase Lot). Great fits: `#3 Golden Ladle` (`Hand`, *Grand Slam Whack*), `#2 Roller Skates` (`Paws`, *Turbo Carve*), `#6 Soda Jetpack` (`Back`, *Fizz Boost*), `#15 Glider Wings` (`Back`, *Thermal Soar*), `#64 Party-Blower Kazoo Mask` (`Face`, *Telescoping Kazoo Poke*).

---

### Episode 2 — Suburban & Rurban: *Operation Crooked Flamingo*

- **Tone & Hook:** Pastel cul-de-sacs locked to synchronized sprinklers and tinny elevator jazz. This block—once the loudest, most chaotic hangout on the island—has been ordered silent and symmetrical for the HOA's annual **Perfection Contest**.
- **Silly Problem:** The HOA President has cordoned off `SuburbanSkatePark` under *"Symmetry Fines"* and put a single flawed keepsake under glass as a stern warning to keep kids quiet and straight.
- **Escalation Gags:**
  1. Carve across manicured lawns at `CulDeSacsPools`, turning synced sprinklers into rainbow geysers and nudging pink flamingos into a wobbly conga line (chain in `WaterTower` pressure geyser or `BotanicalGarden` sprinklers for bonus chaos).
  2. Bowl a giant yard prop / `ShoppingCart` from `StripMall` (or race the `GolfCart` from `GolfCourseClubhouse`) through the judge's table, flipping the perfection scorecard to *"999% WOBBLY."*
  3. Launch Trick Scooters and BMX bikes across `SuburbanSkatePark`'s halfpipe ramps while the skate-park kid whoops and teaches the ferret an accidental kickflip-into-mailbox crash.
  4. Crank the mega-amp at `HeritageAmphitheater` and bonk the contest bell until the decibel meter needle springs right off its dial.
- **Locked Shiny — *The Cracked Teacup*:** Sealed under a velvet cloche at the Perfection Contest labeled **"Specimen #0: Unacceptable Imperfection"**—glued back together slightly off-center, tiny paint chip, **chipped gold star sticker peeling beside the hairline crack**. Pop the cloche like a champagne cork and haul it home.
- **Resolution & Subtext:** The HOA President quits straightening a crooked ribbon, cracks a sheepish grin at the chalk dragon on Curb C, and lets the skate park roar back to life. *Kids:* flamingo dominoes, popping decibel meter! *Adults:* someone *kept* a broken teacup and glued it back crooked—so why label it Specimen #0 instead of tossing it?

| District | `LandmarkId` | Display Name | `hoard_offset` | In-Engine Gag / Quest |
| :--- | :--- | :--- | :--- | :--- |
| `Rurban` | `BotanicalGarden` | Botanical Garden & Conservatory | `[6.0, 0.3, -7.0]` | Shatter planters & blast sprinklers! / *Greenhouse Havoc* (6) |
| `Rurban` | `HeritageAmphitheater` | Heritage Park & Amphitheater | `[0.0, 0.28, -10.5]` | Blast the mega-amp sonic shockwave! / *Concert Crasher* (5) |
| `Rurban` | `GolfCourseClubhouse` | Community Golf Course & Clubhouse | `[-8.0, 0.3, -9.0]` | Race the Golf Cart through ball pyramids! / *Cart Chaos* (6) |
| `Suburban` | `WaterTower` | Water Tower | `[10.0, 0.28, -5.0]` | Trigger the roof-high pressure geyser! / *Geyser Rider* (3) |
| `Suburban` | `CulDeSacsPools` | Cul-de-Sacs & Pools *(Ep 2 Anchor)* | `[-19.0, 0.28, -14.0]` | Crash backyard BBQs, pools & trampolines! / *Pool Party Crasher* (7) |
| `Suburban` | `StripMall` | Strip Mall | `[15.5, 0.3, -10.0]` | Bowling with shopping carts & cakes! / *Aisle Five Cleanup* (8) |
| `Suburban` | `SuburbanSkatePark` | Suburban Skate Park & Splash Pad *(exp.)* | `[-11.0, 0.28, -9.5]` | Hit the halfpipe ramps & splash pad! / *Kickflip Chaos* (6) |

- **Secret Sites & Relics (2):** `Glowshroom Warren` (`Rurban`, *Glowshroom* → **Spore Lantern Crown**), `Cul-de-Sac Bunker Hideout` (`Suburban`, *MaintenanceTunnel* → **Gnome Syndicate Key**).
- **Rail Tie-In (`MainLoop`):** *Rurban North (Botanical)*, *Amphitheater Crossing*, *Golf Course Station*, *Strip Mall South*.
- **Signature Props, Vehicles & Wearables:** `GrillProp`, `RedSoloCupProp`, `BeachBall`, `ShoppingCart`, `CanStack`, `Skateboard`, `GolfBall`, `PottedPlant`, `Balloon`; `GolfCart`, `MintConvertible`, `CompactBlueSedan`, `IceCreamTruck`, Trick Scooter & BMX pair at `SuburbanSkatePark`. Great fits: `#1 Red Solo Cup` (`Head`, *Party Popper*), `#13 Rubber Duck Floatie` (`Back`, *Mega Bounce*), `#93 Helium Balloon Bunch` (`Hand`, *Buoyancy Tie-Up*), `#59 Tinfoil Conspiracy Hat` (`Head`, *Abduction Hotline*), `#70 HOA Reading Glasses` (`Face`, *Violation Citation Volley*), `#50 Self-Checkout Scanner` (`Hand`, *Unexpected Item Eject*).

---

### Episode 3 — Urban & Peri-Urban: *The Blank-Cube Capers*

- **Tone & Hook:** Gleaming brick-and-marble city hushed under stark gallery banners. Inside `CityArtMuseum`, patrons whisper awkwardly around blank white minimalist cubes while giggling at a smudge earns you a damp wipe.
- **Silly Problem:** The Museum Curator has confiscated every *"flawed"* kid drawing—crooked houses, green suns, stick-figure dogs—and sealed them behind blank minimalist cubes in the climate vault.
- **Escalation Gags:**
  1. Lobby approach fails comically against `VelvetStanchion` sensors and polite cleaning bots—forcing an **air-vent infiltration** through the museum's east wall opening beneath `EastVentLintel` (upgraded into a crawlable vent tube in §6) with the red jetpack sputtering lint clouds.
  2. Drop onto `GalleryFloor` / `MezzanineDeck` for squeaky-shoe chases past `MarbleBust` plinths, swapping blank white cubes with ridiculous decoy stacks (`CoffeeCup`, `TrafficCone`, `FloppyFish` lifted from `SeafoodMarket`, crooked ferret doodles).
  3. Sling confiscated kid drawings across every blank pedestal with ladle catapults, tripping polite harp-chord alarms while rallying outside crowds from `FoodTruckPlaza`, `FountainSquare`, and `ArcadeBazaar` (plus booming the belfry bell at `ClockTowerPlaza` or popping the valve at `Aquarium`).
  4. The Curator slips on a stray crayon, lands eye-level with a grinning stick-figure dog, and accidentally laughs out loud—covering his mouth in horror, then grinning for real.
- **Locked Shiny — *The Old Photo*:** Hidden behind the blank minimalist cubes inside the `CityArtMuseum` vault alongside confiscated kid drawings—a creased snapshot of **a kid, a goofy noodle ferret, and a crooked Frontier treehouse**, bearing the **chipped gold star sticker peeling on its bottom-right corner**. *Spoiler discipline:* gallery dust, glare, and the crease keep the kid's face slightly obscured on first grab, and the ferret doesn't *"read"* photos—it sniffs peanut butter and rain on the paper, sneezes, and shoves it home!
- **Resolution & Subtext:** Kid drawings plaster every pedestal and bus stop; `FoodTruckPlaza` honks kazoo fanfares; the Curator tapes one lopsided macaroni collage onto his turtleneck blazer. *Kids:* lint-sneezing vents and swapping boring cubes for silly doodles! *Adults:* wait—there's a *ferret* and a *crooked Frontier treehouse* in that photo. Why was it locked in a museum vault?

| District | `LandmarkId` | Display Name | `hoard_offset` | In-Engine Gag / Quest |
| :--- | :--- | :--- | :--- | :--- |
| `PeriUrban` | `FoodTruckPlaza` | Peri-Urban Food Truck Park *(exp.)* | `[9.5, 0.28, -9.0]` | Pop the soda geyser & raid food trucks! / *Lunch Rush Havoc* (7) |
| `Urban` | `Planetarium` | Planetarium & Science Center | `[-5.8, 0.28, -5.8]` | Bowl swinging planets & grab Space Helmet! / *Orbital Outlaw* (5) |
| `Urban` | `CityArtMuseum` | City Art Museum *(Ep 3 Anchor)* | `[-9.0, 4.7, -8.0]` | Topple marble busts with the Golden Ladle! / *Art Critic* (6) |
| `Urban` | `FountainSquare` | Fountain Square | `[0.0, 0.3, -13.0]` | Ride the plaza fountain geyser! / *Splash Zone* (4) |
| `Urban` | `ClockTowerPlaza` | Historic Clock Tower Plaza | `[0.0, 12.15, -2.4]` | Ring the belfry bell shockwave! / *Bell Ringer* (4) |
| `Urban` | `SeafoodMarket` | Waterfront Promenade & Seafood Market | `[-6.5, 0.55, -5.5]` | Tip seafood crates for a fish avalanche! / *Fish Avalanche* (7) |
| `Urban` | `BoardwalkMarina` | Boardwalk Marina | `[-8.0, 0.65, -5.0]` | Raid the harbor office & springboard! / *Dockside Menace* (5) |
| `Urban` | `Aquarium` | Aquarium & Marine Center | `[7.2, 0.28, -5.8]` | Burst the showcase tank valve! / *Tank Breaker* (6) |
| `Urban` | `ArcadeBazaar` | Midtown Street Market & Arcade *(exp.)* | `[-7.5, 0.28, -7.5]` | Blast the jukebox & pinball bumper! / *High Score Havoc* (6) |

- **Secret Sites & Relics (2):** `Freight Yard Hidden Vault` (`PeriUrban`, *MaintenanceTunnel* → **Brass Dispatch Whistle**), `Seawall Smuggler Arch` (`Urban`, *SeaCave* → **Harbor Master Seal**).
- **Rail Tie-In (`MainLoop` → cross-bay):** *Peri-Urban Art Museum* and *Planetarium Junction* sit right on the run toward `rail_cross_bay_link`.
- **Signature Props, Vehicles & Wearables:** `MarbleBust`, `Painting`, `VelvetStanchion`, `GlassCase`, `PlanetOrb`, `SeafoodCrate`, `FloppyFish`, `PizzaBox`, `CoffeeCup`, `TrafficCone`, `TrashCan`; `YellowRetroTaxi`, `YellowDeliveryVan`, `PoliceSuv`, `Speedboat`. Great fits: `#5 Space Helmet` (`Head`, *Zero-G Bubble* — grab right at `Planetarium`!), `#19 Tuba Horn` (`Hand`, *Honk Shockwave*), `#20 Grapple Plunger` (`Hand`, *Plunger Yoink*), `#25 Disco Afro` (`Head`, *Funky Fever*), `#32 Mime Beret` (`Head`, *Invisible Mime Wall*), `#79 Ferret Sock-Thief Cape` (`Back`, *Barefoot Shoe-Heist*).

---

### Episode 4 — Megalopolis: *Schedule Off the Rails*

- **Tone & Hook:** Spotless pastel-silver skyline ticking on clockwork anxiety. Commuters march single-file along painted sidewalk arrows, eyes fixed straight ahead, humming muted muzak under the looming **Observation Dome**.
- **Silly Problem:** The entire city runs on one rigid commuter timetable (`MegalopolisLoop` linked via `rail_cross_bay_link`) feeding security gates around `ObservationDome`'s lower display atrium—where a glowing, crooked childhood trophy sits sealed behind sterile glass like a crown jewel.
- **Escalation Gags:**
  1. Jam turnstiles at `MetroSkybridgePlaza` with balloons and ladle bonks, launch off the helipad updraft, and ride the roof of a 2-car `RailTrain` (`TRAIN_CAR_COUNT = 2`) with the red jetpack firing backward—flipping departure boards to *"LATE? / FUN? / WOBBLE!"*.
  2. Derail the commuter rhythm across all four Megalopolis stations (*Lighthouse Terminal*, *Observation Dome Stop*, *Star Fort Overlook*, *Carnival Pier Express*): loop lane arrows, domino `Suitcase` carts, fire coastal cannons at `HistoricFort`, and bounce near the Ferris wheel and dunk tank at `CarnivalPier` until single-file commuters bump shoulders—and remember how to laugh.
  3. Sneak up via `CoastalLighthouse`'s lantern vent or straight off the stalled sky-tram, hop across polite cleaning bots' foam heads, and crack the lower atrium display lock inside `ObservationDome`.
  4. Yank **The Glowing Kid's Trophy** loose—triggering the first *genuinely quiet* pause over the PA loudspeakers before a frantic, trembling polite alarm sends the ferret bolting home to its main den with prize #4.
- **Locked Shiny — *The Glowing Kid's Trophy*:** A lopsided, homemade childhood trophy (crinkled tin-foil cup, crooked clay base, warm inner glow, **chipped gold star sticker peeling at one corner**) encased inside `ObservationDome`'s lower display atrium.
- **Resolution & Subtext:** Derailing the schedule turns gridlock into dancing crosswalks and tuba-blaring relief—*until* placing Trophy #4 inside the Main Hoard Den snaps the entire story inside out (§5.4) and triggers the playable Dome finale (§5.5). *Kids:* train-roof jetpack derailment and glowing trophy getaway! *Adults:* the PA voice just stopped scolding—it sounds like it misses how loud the old pier used to be.

| District | `LandmarkId` | Display Name | `hoard_offset` | In-Engine Gag / Quest |
| :--- | :--- | :--- | :--- | :--- |
| `Megalopolis` | `CoastalLighthouse` | Coastal Lighthouse & Maritime Museum | `[0.0, 22.35, 4.3]` | Sneak up the lantern vent & sink ships! / *Beacon Bandit* (4) |
| `Megalopolis` | `ObservationDome` | Observation Dome *(Ep 4 & Climax Anchor)* | `[0.0, 9.2, -13.0]` | Zip through vents & spin the telescope! / *Dome Intruder* (5) |
| `Megalopolis` | `HistoricFort` | Historic Fort & Coastal Overlook | `[0.0, 0.65, -8.5]` | Fire coastal cannons across the bay! / *Cannonball Ferret* (4) |
| `Megalopolis` | `CarnivalPier` | Carnival Pier | `[-12.0, 0.65, 4.0]` | Bounce near the Ferris Wheel & dunk tank! / *Pier Pressure* (6) |
| `Megalopolis` | `MetroSkybridgePlaza` | Metro Skybridge Plaza & Helipad *(exp.)* | `[-8.0, 0.28, -8.5]` | Launch off the helipad updraft! / *Rush Hour Riot* (6) |

- **Secret Sites & Relics (3):** `Basalt Tide Vault` (`Megalopolis`, *SeaCave* → **Tidekeeper Compass**), `Star Fort Catacombs` (`Megalopolis`, *AncientVault* → **Bastion Signet**), `Stargazer Sub-Vault` (`Megalopolis`, *AncientVault* → **Astrolabe Ferret Medallion**).
- **Bridges & Rail (`MegalopolisLoop` + Cross-Bay):** *Northern Highway Bridge*, *Central Suspension Bridge*, *Southern Coastal Crossing*; stations *Lighthouse Terminal*, *Observation Dome Stop*, *Star Fort Overlook*, *Carnival Pier Express* connected to `MainLoop` via `rail_cross_bay_link`.
- **Signature Props, Vehicles & Wearables:** `ModelShip`, `Cannonball`, `Suitcase`, `Balloon`, `BeachBall`; `RailTrain`, `FireTruck`, `GarbageTruck`, `DumpTruck`, `Speedboat`. Great fits: `#9 Crown of Chaos` (`Head`, *Royal Edict*), `#22 Chrono Stopwatch` (`Hand`, *Time Freeze*), `#24 Fireworks Pack` (`Back`, *Skyrocket Salvo*), `#56 Toy Train Conductor Cap` (`Head`, *Conga Express Coupling*), `#45 Dual Roomba Paws` (`Paws`, *Autonomous Bump-Turbo* — cleaning-bot foil!), `#99 Tax-Audit Briefcase` (`Hand`, *Asset Seizure Slam*).

---

## 5. The Five Gameplay-Feel Pillars

### 5.1 Visible Order vs. Madness Biome Shifts

Every biome starts noticeably too stiff—straight-line NPCs, muted elevator music, overly neat props—and visibly loosens the moment its episode wraps:

| Episode / Biome Pair | Axis | Before: **Order** (Start) | After: **Madness** (Post-Episode Bloom) |
| :--- | :--- | :--- | :--- |
| **Ep 1: Frontier & Rural** | **NPC Posture & Movement** | Straight-backed ranger marching rigid patrol squares; campers spaced evenly at benches. | Ranger tumbling/playing fetch with the stray dog; campers lounging sideways, waving sticks, laughing. |
| | **Visuals & Props** | Levelled/straightened pines, orange *"PUDDLE PAUSED"* cones, neat firewood cubes, stiff checklist boards. | Crooked pines sprouting rope swings, open muddy puddles, scattered camp chairs, floating **balloons**, dog-toy scatter. |
| | **Lighting & Palette** | Cool desaturated overcast beige-mint; flattened shadows. | Warm golden-hour amber filtering through pines, bright bandana/balloon pops, sparkling puddle reflections. |
| | **Music & Audio Layers** | Single muted elevator-organ loop + metronomic clockwork foghorn. | Bouncy acoustic guitar + **kazoo** melody + goofy goose-honk foghorn + happy bark bursts layered in. |
| **Ep 2: Suburban & Rurban** | **NPC Posture & Movement** | Single-file sidewalk walkers checking watches; HOA judges pacing with protractors and stern nods. | Kids carving wide looping figure-eights on skateboards; neighbors sitting crookedly on steps, clapping and tossing streamers. |
| | **Visuals & Props** | Identical mirrored pink flamingos, ruler-trimmed hedges, *"SILENCE"* yard signs, cordoned skate ramps, velvet cloche. | **Crooked lawn chairs**, rainbow **chalk art** across cul-de-sacs, flamingo conga lines, **balloons** on mailboxes, roaring skate park. |
| | **Lighting & Palette** | Crisp sterile pastel mint/cream noon glare; low saturation. | Bright Saturday-morning sun, sidewalk-chalk primary pops, sparkling sprinkler rainbows. |
| | **Music & Audio Layers** | Tinny cul-de-sac **muted elevator music** + rhythmic sprinkler *tick-tick-tick*. | Upbeat bass + handclaps + **kazoo** riffs + distant skateboard wheel clatter and kid cheers. |
| **Ep 3: Urban & Peri-Urban** | **NPC Posture & Movement** | Hushed museum guests shuffling heel-to-toe with clasped hands; rigid street queues facing forward. | Guests pointing, squatting to laugh at doodles, waving arms; street crowds dancing around food trucks. |
| | **Visuals & Props** | Blank minimalist white cubes, velvet ropes, *"NO SMUDGES"* plaques, swept-clean blank sidewalks. | Kid drawings taped over cubes & lamp posts, macaroni-glitter banners, **chalk art** murals, tipped traffic-cone sculptures, confetti, **balloons**. |
| | **Lighting & Palette** | Flat fluorescent gallery white & desaturated slate. | Warm afternoon gallery bounce, vibrant crayon primaries, festive string lights glowing outside. |
| | **Music & Audio Layers** | Hollow ambient hum + polite harp chime + squeaky shoe taps. | Syncopated snare brushes + playful **tuba** bassline + whistling **kazoo** harmonies + laughter swells. |
| **Ep 4: Megalopolis** *(Post-Ep 4 → Post-Game)* | **NPC Posture & Movement** | High-stress commuters locked in rigid arrow lines, briefcases glued to sides, zero eye contact. | Commuters wandering off-line in laughing groups; post-climax whole-city cheering, waving arms, and tossing paper airplanes at the ferret. |
| | **Visuals & Props** | Spotless glass corridors, painted lane arrows, sealed `ObservationDome` shield, sterilized blank plazas. | Derailed festive sky-tram floats, **crooked lawn chairs** on rooftop plazas, sidewalk **chalk art**, **balloons** drifting past towers, shattered pastel-confetti Dome shutters. |
| | **Lighting & Palette** | Sterile silver-lavender corporate twilight; frosted glass diffusion. | Warm sunset gold & `CarnivalPier` neon reflections spilling freely across glass towers and newly uncovered puddles. |
| | **Music & Audio Layers** | Low-pass **muted elevator music** + sync-locked chime tones + quiet PA sighs. | Full island joy-jam: layered **tuba** oom-pah, soaring **kazoo** choir, skate wheels, friendly foghorn harmony, clinking teacups, and cheering crowds. |

---

### 5.2 The Recurring Clue & Shiny Ledger

Every episode's locked Shiny carries one tiny, diegetic **chipped gold star sticker**—peeling slightly at one corner. It reads purely as cute worn-toy prop art until Beat 4 of the climax reveals the exact matching **half-used roll of chipped gold star stickers** inside the Founder's desk drawer. *(Alternate marks—*crayon initial* and *tiny red ribbon*—are compared in [§7 Open Creative Decisions](#7-open-creative-decisions).)*

| # | Shiny Prize | Episode & Stash | Where the Chipped Gold Star Sticker Sits | Ferret's Sensory Hook |
| :---: | :--- | :--- | :--- | :--- |
| **1** | **The Rusty Soup Ladle** | Ep 1 — Ranger's Tidy checklist stash (`FireLookout`) | Peeling slightly near the dented rim. | Old soup & faint peanut butter. |
| **2** | **The Cracked Teacup** | Ep 2 — Velvet cloche *"Specimen #0: Unacceptable Imperfection"* (`CulDeSacsPools`) | Peeling beside the crooked glued hairline crack. | Warm chamomile & childhood chalk dust. |
| **3** | **The Old Photo** | Ep 3 — Sealed vault behind blank cubes (`CityArtMuseum`) | Peeling on the bottom-right corner *(kid's face slightly creased/obscured on first grab)*. | Rain-soaked paper & peanut butter fingerprint. |
| **4** | **The Glowing Kid's Trophy** | Ep 4 — Sealed display atrium (`ObservationDome`) | Peeling on the front edge of the crooked clay base. | Tin-foil rattle, warm hum & familiar hand-scent. |
| **★** | **The Source Roll** | Climax Beat 4 — Founder's top desk drawer (`ObservationDome`) | Half-used roll peeling at the *exact same corner*, beside a crumpled treehouse sketch. | One loose sticker flaps right onto the ferret's wet nose. |

---

### 5.3 Funny-Yet-Lonely PA Voice Script Progression (20 Lines)

Broadcast from pastel-mounted neighborhood loudspeakers with crisp early politeness that gradually develops unscheduled pauses, trailing sentences, and lonely slips about the old island:

| # | Stage | Exact Loudspeaker Line |
| :---: | :--- | :--- |
| **1** | Onboarding | *"Welcome to Island Standard Harmony. Please keep elbows inside your smile and feelings on silent."* |
| **2** | Onboarding | *"Puddle splashing is paused until further notice."* |
| **3** | Ep 1 — Frontier | *"Reminder: Foghorns are for scheduled fog only. Unscheduled honesty will be logged."* |
| **4** | Ep 1 — Frontier | *"Crooked pine trees are currently undergoing straightening. Thank you for remaining perpendicular."* |
| **5** | Ep 1 — Resolution crack | *"Attention Frontier Sector: A stray dog has breached checklist perimeter. Do not pet. Repeat, do—oh, fine, he has very soft ears."* |
| **6** | Ep 2 — Suburban | *"Lawn inspection at 08:00. Blades exceeding forty-five degrees of personality will be trimmed with extreme politeness."* |
| **7** | Ep 2 — Suburban | *"Giggling on cul-de-sacs is now capped at two polite chuckles per household."* |
| **8** | Ep 2 — Resolution crack | *"Noise complaint logged at the skate park. Also... someone drew a chalk dragon on Curb C. It is... surprisingly well proportioned."* |
| **9** | Ep 3 — Urban | *"The Art Museum reminds guests that blank cubes require zero dusting and never break anyone's heart."* |
| **10** | Ep 3 — Urban | *"Confiscated crayons may be reclaimed in thirty-five business years."* |
| **11** | Ep 3 — Resolution crack | *"Please report any loose photographs to Lost & Forgotten. Wait—who put macaroni glitter on the museum floor?"* |
| **12** | Ep 4 — Megalopolis | *"Commuters: walk in single file, blink every four seconds, and avoid making eye contact with nostalgia."* |
| **13** | Ep 4 — Megalopolis crack | *"Notice: Nostalgic daydreaming delays the skybridge by six seconds. I used to—ahem—trains depart on schedule."* |
| **14** | Ep 4 — Megalopolis pier slip | *"Reminder: The carnival pier is... quiet today. I miss how loud it used to be when the ferris wheel squeaked. ...Resume walking, please."* |
| **15** | Pre-Climax — 4/4 Den Reveal | *"Alert: Unauthorized treehouse geometry detected on Frontier-edge soil. Initiating Frosted Glass Mode."* |
| **16** | Pre-Climax — Dome Lockdown | *"Nothing breaks if nobody plays with it. ...Right? Someone please keep everything right where it is."* |
| **17** | Climax — Vent Entry | *"Excuse me, small noodle intruder—please stop putting the soup ladle in the vent—that one still smells like..."* |
| **18** | Climax — Console Approach | *"Wait. Don't drop that! If you crack the console, everything gets messy again and I can't... I can't hold it all still by myself."* |
| **19** | Post-Game Celebration | *"Island Update: All checklists have been converted into paper airplanes. Puddle splashing is permanently unpaused."* |
| **20** | Post-Game Celebration | *"Attention everyone: that ferret stole my best trophy. Somebody hand him a kazoo."* |

---

### 5.4 Main Hoard Den as the Visual Twist (Zero Lore Menus)

> **Design Rule:** Zero text boxes, zero codex entries, zero *"Lore Unlocked!"* banners. The entire backstory snaps together physically inside the ferret's **main hoard den** using prop silhouettes and warm lighting—kids cheer the messy fort; older players feel their stomach drop.

| State | Hero Shiny Placed | Accompanying "Random" Scraps Dragged Home | Emerging Silhouette (What Player Sees) |
| :---: | :--- | :--- | :--- |
| **0/4** | *(None — bare burrow & red blanket)* | One bent twig, a soda cap, loose pine needles. | Purely a silly pet's trash nest. |
| **1/4** | **The Rusty Soup Ladle** *(Ep 1)* | Split Frontier planks, knotted rope scrap, crooked tin funnel. | Still reads like slapstick clutter—except the planks lean suspiciously like **stilts and a rickety rope ladder**. |
| **2/4** | **The Cracked Teacup** *(Ep 2)* | Half-painted fence slats, mini chalk flag, crooked lawn-chair ribbon. | The teacup perches like a tiny chimney beside a boxy deck floor; **a miniature porch railing** forms. |
| **3/4** | **The Old Photo** *(Ep 3)* | Folded kid drawings, mismatched cardboard roof shingles, crayon-tinted glass shard. | Framed inside the cardboard wall like a crooked window; sharp-eyed players blink: *"Wait—is that shaped like a... **little house**?"* |
| **4/4** | **The Glowing Kid's Trophy** *(Ep 4)* | Bent rail spike, loose carnival bulb wire, tin-foil star banner. | The trophy clicks atop the crooked spire like a glowing backyard lantern—**completing a miniature replica of the Founder's forgotten Frontier treehouse.** |

**Exact Camera Pull-Back Beat (at 4/4 Placement):**

1. Ferret drops **The Glowing Kid's Trophy** onto the crooked spire, gives it one proud butt-*bop*, and lets out a happy `Dook`.
2. Ambient hoard-den chime fades down—no manipulative sad-violin swell, just **one soft music-box echo of the Frontier kazoo melody**.
3. The camera smoothly **pulls back and tilts slightly up/sideways** so the Trophy's warm glow casts a treehouse shadow across the burrow wall right beside the creased **Old Photo**.
4. Hold that quiet wide frame for **~3–4 seconds** with **zero UI text**—before PA Line #15 crackles overhead (*"Unauthorized treehouse geometry..."*) and glowing frosted glass shutters rise across the distant `ObservationDome`.
5. Control snaps straight back: the ferret scoops the entire absurd bundle (all 4 Shinies + junk planks + drawings!) onto a rattling jetpack rig for the final playable dash into the Dome vents.

---

### 5.5 Playable Slapstick Climax Heist & Joyful Post-Game Sandbox

> **Design Rule:** Never slam the brakes for a long sad cutscene. Keep the player jetpacking, ragdolling, and steering right through the climax so the two-part Pixar gut-punch hits **mid-stunt**.

1. **Beat 1 — Vent Jetpack Infiltration *(Playable)*:** Launch from `MetroSkybridgePlaza` straight into `ObservationDome`'s giant intake vent dragging your bundled hoard. The red jetpack (`#6 Soda Jetpack`) sputters soot, crayon shavings, and confetti as you weave past spinning pastel fan blades and ping-pong off duct corners in noodle ragdoll. PA Line #17 plays muffled through the ductwork, losing its crisp corporate polish.
2. **Beat 2 — Polite Cleaning Bot Gauntlet *(Playable)*:** Burst into the whisper-quiet upper Dome ring (`ObservationDomeGlass` / `UpperGallery` overlooking the whole island), with a glowing **glass Control Console** at center holding the world's stillness lock and a stunned cardigan-clad **Founder** backing toward their desk. **Polite Cleaning Bots** glide in with foam bumpers, apologizing while nudging you toward Zone Center (*"Excuse me—oop, pardon—re-centering!"*). Bonk, noodle-spin, and bowl right through them—zero lethal penalties, pure bumper-car slapstick.
3. **Beat 3 — The Great Vent Dump *(Playable Trigger)*:** Whack the ceiling vent release grate with your soup ladle / headbutt switch. **Physics avalanche:** your entire mismatched hoard pours out of the vents onto the sterile pastel floor—crooked sticks, bouncing teacups, fluttering kid drawings, pink flamingo feathers, chalk dust, and all 4 Shinies. Cleaning bots panic politely (*"Ooh, that's—that's not on the chart—"*).
4. **Beat 4 — Desk-Drawer Gold Star Match *(Playable Sightline Gag)*:** Slide/ragdoll across the Founder's glass desk to scoop up **The Glowing Kid's Trophy**; the impact bumps the top drawer wide open. Inside (no pause menu!): a **half-used roll of chipped gold star stickers**—peeling at the *exact same corner* as all 4 Shinies—beside a crumpled childhood sketch of a crooked treehouse. One loose sticker flaps right onto the ferret's wet nose.
5. **Beat 5 — Skate-Ramp Trophy Launch into the Glass Console *(Playable Stunt)*:** Toppled blank white cubes + a tipped supply cart (or borrowed `SuburbanSkatePark` ramp panel) form a makeshift **launch ramp** aimed straight at the towering glass Control Console. Line up **The Glowing Kid's Trophy**, ignite the rattling red jetpack, and dive headlong to punt/ride the trophy off the ramp right into the console! PA Line #18 trembles over the speakers.
6. **Beat 6 — Mid-Stunt Two-Part Reveal *(~3s Bullet-Time Hang via `time_freeze.rs`, Zero Cutscene Cut)*:** As **The Glowing Kid's Trophy** spins toward the glass alongside your ear-flapping ragdoll ferret, time stretches briefly:
   - The frame aligns **all 4 Shinies**—**Rusty Soup Ladle**, **Cracked Teacup**, **Old Photo** fluttering against the glass, and **Glowing Kid's Trophy**—each glinting its **chipped gold star sticker** matching the desk drawer.
   - **Both reveals land in one heartbeat:** *(1)* your "selfish" hoard is the Founder's forgotten Frontier childhood, dragged back by the ferret who never forgot them; *(2)* the Founder isn't evil—they're grieving the island growing up, scared things will break again.
   - The Founder drops their clipboard—not hitting any alarm—eyes wide and shining as they recognize their crooked old noodle friend mid-flight, exhaling a half-laugh, half-sob.
7. **Beat 7 — Shatter & Release *(Full-Speed Impact)*:** *SMASH!* Trophy meets sterile glass console (`SfxKind::GlassShatter`)—zero violence, pure pastel-glass sparkle, confetti, and rainbow light burst! Immediately outside the giant dome panes, frosted shutters pop open across every biome, rigid barriers tip over, crooked trees bounce upright, puddles refill, and distant foghorn + kazoo + tuba cheers echo upward.
8. **Beat 8 — Joyful Cheering Sandbox *(Instant Hand-Back)*:** Zero hard cut or credits wall forcing you out. Control returns immediately inside the confetti-filled Dome. The Founder sits laughing on the crooked trophy base with a chipped gold star sticker stuck crookedly on their forehead, tossing a puddle ball while polite cleaning bots wear crooked paper hats and toss balloons. PA Lines #19 & #20 play island-wide. **Post-game sandbox stays completely open:** keep causing ragdoll mayhem everywhere—now with every biome's locals clapping, honking, and cheering your stunts instead of lecturing you.

---

## 6. Codebase Grounding & Implementation Hooks

> **Wearables doc drift note:** [`wearables-100-catalog.md`](./wearables-100-catalog.md) still marks `#1–#30` implemented / `#31–#100` proposed and has drifted from live Rust on Pack 2/3 `#` numbering and two `ability_name` strings (`PartyKazooMask`: *Telescoping Kazoo Poke*; `MimeBeret`: *Invisible Mime Wall*). **All 100 `GearKind` wearables (`GearKind::COUNT == 100`) are registered in live code** via `BASE_GEAR_COUNT = 50` in [`rust/src/player/gear/catalog.rs`](../rust/src/player/gear/catalog.rs) and `PACK3_GEAR_COUNT = 50` in [`rust/src/player/gear/catalog_pack3.rs`](../rust/src/player/gear/catalog_pack3.rs). All wearable `#` numbers and ability names in §4 reflect live Rust (1-based `GearKind` index).

### Existing In-Engine Systems (Ready to Reuse)

| Domain | Verified Repo File(s) | Live Capability |
| :--- | :--- | :--- |
| **World Landmarks & Hoard Dens** | [`rust/src/world/landmarks.rs`](../rust/src/world/landmarks.rs), [`rust/src/world/builders/mod.rs`](../rust/src/world/builders/mod.rs), [`rust/src/world/streamer.rs`](../rust/src/world/streamer.rs) | 33 authored landmarks across 7 districts, each with a `HoardDenInfo` drop-off node; 27 `GagTrigger` placements across 8 `GagKind`s; 22 `add_enterable_room` + 2 `add_enterable_room_with_vis` calls (`24` enterable rooms total, including `FireLookout`'s `LookoutCab` and `ClockTowerPlaza`'s shaft; seeded interiors in `rust/src/world/interiors/`). |
| **Secret Caves & Relics** | [`rust/src/world/caves/registry.rs`](../rust/src/world/caves/registry.rs) | 12 authored secret sites (`6 CaveSystem + 6 SecretArea`) with named relics ready for optional lore-free keepsake nods. |
| **Rail Loops, Stations & Bridges** | [`rust/src/world/map/networks.rs`](../rust/src/world/map/networks.rs) | `MainLoop` (6 stations), `MegalopolisLoop` (4 stations), `rail_cross_bay_link`, 3 bay bridges, and 3 river bridges. |
| **Hero Builder Geometry** | [`rust/src/world/builders/frontier.rs`](../rust/src/world/builders/frontier.rs), [`urban.rs`](../rust/src/world/builders/urban.rs), [`megalopolis.rs`](../rust/src/world/builders/megalopolis.rs) | `FireLookout` (`LookoutCab`, `LaunchTrampoline`), `CityArtMuseum` (`EastVentLintel` wall gap), `ObservationDome` (`ObservationDomeGlass`, `ObservatoryCore`, `ObservatoryCoreInterior`, `DomeLaunchPad`). |
| **NPCs & Ragdolls** | [`rust/src/physics/people/mod.rs`](../rust/src/physics/people/mod.rs) | 30 skinned `PersonKind` characters across 5 sheets mapped from 11 human `NpcRole`s + chickens, all supporting Jolt ragdoll physics. |
| **Props & Vehicles** | [`rust/src/physics/props.rs`](../rust/src/physics/props.rs), [`rust/src/physics/vehicles/mod.rs`](../rust/src/physics/vehicles/mod.rs), [`rust/src/world/road_graph.rs`](../rust/src/world/road_graph.rs) | 35 rigid-body `PropKind`s (`ALL_PROP_KINDS`) + hoard tether delivery; 12 `RoadVehicleKind`s, `RailTrain` (`TRAIN_CAR_COUNT = 2`), specialty rides (`MineCart`, `RiverKayak`, `Tractor`, `GolfCart`, `Speedboat`, `TrickScooter`, `BmxBike`), `RoadTrafficSim`. |
| **Wearables & Bullet-Time** | [`rust/src/player/gear/catalog.rs`](../rust/src/player/gear/catalog.rs), [`catalog_pack3.rs`](../rust/src/player/gear/catalog_pack3.rs), [`rust/src/physics/time_freeze.rs`](../rust/src/physics/time_freeze.rs) | All 100 `GearKind` wearables with `[V]` physics abilities; reusable slow-mo / bullet-time freeze system ideal for Climax Beat 6's ~3s mid-stunt reveal. |
| **Audio & Activities** | [`rust/src/game/audio.rs`](../rust/src/game/audio.rs), [`rust/src/game/activities/`](../rust/src/game/activities/) | 63 procedural `SfxKind` one-shots (`22,050 Hz` PCM, incl. `Dook`, `LadleClang`, `GlassShatter`, `HoardChime`, `LandmarkFanfare`, `TrainHorn`, `TrainWhistle`, `TubaHonk`, `BalloonSqueak`, `AirhornCheer`, `SecretDiscovery`, `RelicPickup`); 30 Golden Ferret Trophies, 24 Stunt Rings, 14 District Challenges, 6 Sprint Races, 24 Mischief Tasks. |

### New Story, Audio & Visual Hooks Required

- **Episode Progression & 4 Locked Shinies:** Episode completion flags (`Ep 1–4`), four unique hero Shiny props (*Rusty Soup Ladle*, *Cracked Teacup*, *Old Photo*, *Glowing Kid's Trophy*) with the shared chipped gold star sticker decal, and hoard-delivery hooks routed through the canonical `HoardDen` owner.
- **Order vs. Madness Biome Transformation:** Per-district NPC steering/posture toggle (rigid straight-line patrol → loose bouncy/cheering crowds), Order/Madness prop visibility swap sets (blank minimalist cubes → kid drawings; puddle cones → open puddles; neat lawns → crooked chairs, chalk art, balloons), and biome lighting/palette shifts driven through `RenderingServer.global_shader_parameter_set(...)`.
- **Dynamic Music & Audio Bus Layering:** [`rust/src/game/audio.rs`](../rust/src/game/audio.rs) currently ships SFX one-shots only (no background music, ambient loops, or bus mixing). Add a muted elevator-music base loop plus dynamic kazoo, tuba, percussion, and cheering stems tied to each biome's Order/Madness state.
- **PA Loudspeaker Announcer Queue:** World-mounted loudspeaker props across districts, distance-attenuated filtered PA voice playback, subtitle trigger queue, and Ep 4 trailing-off / pier-memory delivery for lines #1–#20.
- **Named Story NPCs & Polite Cleaning Bots:** Stray dog NPC (`Ep 1` Ranger reunion), distinct emote/animation beats for Lookout Ranger, HOA President, Skate-Park Kid, Museum Curator, and the Founder silhouette, plus autonomous foam-bumper **polite cleaning bots** inside `ObservationDome` (and optional `CityArtMuseum` patrol).
- **Playable Air-Vent Crawlways:** Today `EastVentLintel` in `urban.rs` is only a wall opening and `VentMetal` in [`rust/src/world/materials.rs`](../rust/src/world/materials.rs) is only a material. Author real navigable, jetpackable collider tubes inside `CityArtMuseum`, `CoastalLighthouse`, and `ObservationDome` (including the vent-dump drop chute).
- **Dynamic Main Hoard Den Treehouse Assembly:** Incremental prop-cluster placement (`0/4 → 4/4` Shinies + junk scraps forming the miniature Frontier treehouse) plus a one-shot camera pull-back reveal beat with zero lore UI menus.
- **Observation Dome Climax Finale:** Founder desk with bump-open drawer + chipped gold star sticker roll, shatterable **glass Control Console** target (upgrading static `ObservationDomeGlass` / `ObservatoryCore` props with shard physics + `SfxKind::GlassShatter`), makeshift skate-ramp placement aimed at the console, commuter rail-schedule derail event, and persistent post-game cheering sandbox toggle.

---

## 7. Open Creative Decisions

| Decision Axis | Canonical Choice (Used Above) | Alternate Option(s) | Trade-Off Summary |
| :--- | :--- | :--- | :--- |
| **Founder ↔ Ferret Relationship** | **Option B — Childhood Kid Friend / Old Owner** *(recommended)* | **Option A — Complete Stranger** *(unrelated wild chaos gremlin who accidentally reunites a stranger with their lost childhood)* | **Option B** hits the Pixar *"silly & sad"* gut-punch hardest—scent and muscle-memory hoarding make the 4/4 treehouse reveal deeply personal and explain *why* this ferret treasures this person's junk. **Option A** keeps purer trickster fairytale distance (anyone can wake up a grieving grown-up), at the cost of a softer Beat 6 payoff. |
| **Antagonist Faction Name** | **The Tidy Corporation** | **Ministry of Stillness** | **The Tidy Corporation** reads crisp, funny, pastel-corporate, and instantly clear for kids *(laminated checklists, symmetry fines)*. **Ministry of Stillness** sounds slightly more poetic and melancholy—leaning heavier on *"Sad"* and lighter on Saturday-morning *"Silly."* |
| **Recurring Mark on All 4 Shinies** | **Chipped Gold Star Sticker** *(peeling at one corner)* | **1. Crayon Initial** / **2. Tiny Red Ribbon** | **Chipped Gold Star Sticker** reads cleanly at 3D kid scale, signals age/care, and sets up an unmistakable desk-drawer reveal (half-used sticker roll). **Crayon Initial** feels handmade and warmer but is harder to spot during fast 3D physics. **Tiny Red Ribbon** pops sharply in motion and echoes the red jetpack visually, though its desk-drawer reveal lands slightly weaker than a childhood sticker roll. |
