<img src="assets/logo.png" width="128" align="right" alt="Logo: a hammer smashing a screen">

# Desktop Destroyer

Smash, burn, paint, freeze, zap, and infest a picture of your own desktop. A tribute to the classic Windows toy
*Desktop Games / Stress Reducers* (2000), rewritten from scratch in Rust + `wgpu` with **80 ray-marched 3D tools**,
a **hybrid 128-bone glTF `.glb` 3D model loader**, and **fully synthesized audio**.

![A wrecked desktop](docs/mayhem.jpg)

Nothing real is harmed: the program takes a screenshot of your monitor, keeps it in memory only, and lets you
wreck that copy. The picture is never saved or sent anywhere. Press `Esc` to return to the tool launcher (and `Esc`
again to quit).

## 80 Tools Across 4 Categories

Pick any tool from the scrollable title screen, or switch at any time using the auto-hide bottom toolbar, right-click
menu, keyboard shortcuts, or mouse wheel.

| F1 Classics | F2 Everyday & Chaos |
|---|---|
| ![F1 Classics](docs/tab1.jpg) | ![F2 Everyday & Chaos](docs/tab2.jpg) |
| **F3 Weapons & Sci-Fi** | **F4 Pop Culture** |
| ![F3 Weapons & Sci-Fi](docs/tab3.jpg) | ![F4 Pop Culture](docs/tab4.jpg) |

| Category | Tools |
|---|---|
| **F1 Classics** (20) | Hammer, Chain-saw, Machine gun, Flame-thrower, Color-thrower, Phaser, Stamp, Termites, Washing, Anvil, Cream pie (lobbed), Black hole, Bomb duck, Cat paw, Magnet, Coffee, Plunger, Bowling (10-pin rack + Strike), Axe, Frying pan |
| **F2 Everyday & Chaos** (20) | Boxing glove, Fly swatter, Grand piano, Meteorite, Egg (lobbed), Snowball (grows as it rolls), Katana, Power drill, Scissors, Magnifier, Spray paint, Paint roller, Rainbow pen, Ketchup, Acid, Slime bucket, Freeze ray, Eraser, Vacuum cleaner, Lipstick |
| **F3 Weapons & Sci-Fi** (20) | Pump shotgun, Nail gun, Lightning wand, Firework, Dynamite, Big red button, Chickens & Roosters, BSOD USB, Steamroller, Ray Gun, Thundergun, Monkey Bomb (attracts zombies + explodes), Portal Gun (linked teleportation), Gravity Gun, Tool Gun, Crowbar, Lightsaber, Diamond Pickaxe, Tortoise (sprouts & munches dandelions), Snail (glides leaving iridescent slime trails & retracts when startled) |
| **F4 Pop Culture** (20) | Infinity Gauntlet, Pikachu, Green Shell, Boomerang, Arm Cannon, Kirby, Sackboy (autonomous Popit thread + stickers & 3D craft props), Blades of Chaos, Keyblade, TNT Crate, Energy Sword, Needler (supercombine), Creeper, BFG 9000, C4 Bomb, Holy Hand Grenade, Super Sheep, Sonic, Pac-Man, Tetromino (stacking blocks) |

## Controls

| Control | Action |
|---|---|
| Left click / hold | Use the active tool |
| Right click | Open / close the quick category menu |
| `Esc` | Return to the scrollable title screen (press `Esc` on title screen to quit) |
| `←` / `→` or Mouse wheel | Next / previous tool across all 80 tools |
| `↑` / `↓` or `F1`–`F4` | Switch category tab |
| `1`–`9`, `0` (`Shift` for 11–20) | Pick tool slot within the active category |
| `Tab` | Toggle the auto-hide bottom toolbar (appears for 5s on launch, or when moving the mouse near the bottom) |

## Custom `.glb` 3D Models (Optional, Local Only)

Every tool ships with a built-in procedural ray-marched SDF 3D model, so the app works out of the box with zero
external assets.

If you want to override any tool with a real 3D mesh, drop a glTF 2.0 binary file into `models/<tool-slug>.glb`
(see [models/README.md](models/README.md) for the exact slug names). The engine automatically loads:
- Multi-material PBR textures and emissive channels
- Up to **128-bone skeletal skinning** with SLERP interpolation and automatic walk/run animation selection
- Optional `models/<tool-slug>.rot` orientation/scale/offset overrides (`rx ry rz [scale [ox oy]]`)

Local `.glb`, `.gltf`, and `.rot` files are ignored by `.gitignore` and never committed to this repository.

## Build & Run

Windows 10 or 11, a GPU with Vulkan or DirectX 12, and a recent stable [Rust](https://rustup.rs) toolchain:

```bash
cargo run --release
```

On the very first start, the graphics driver compiles the WGSL shaders, so a tool may take a moment to appear.
Drivers cache compiled pipelines for subsequent launches.

### Headless CLI Modes

| Command | Result |
|---|---|
| `--demo DIR [tool...]` | Plays tools on a synthetic desktop and writes PNG screenshots |
| `--gallery DIR` | Renders all 4 category sheets (`tab1.png`–`tab4.png`) in 4× SSAA |
| `--bench [tool...]` | Measures frame times in 1920×1080 |
| `--sprite TOOL FILE` | Renders one tool alone on a transparent 1024×1024 background |
| `--wav DIR` | Exports synthesized sounds as WAV files |

Set `DESKTOP_DESTROYER_STATS=1` to print the average frame rate on exit.

## Architecture

- **Ray-marched 3D tools** (`src/shaders/tool.wgsl`): signed distance fields with soft penumbra shadows, ambient
  occlusion, subsurface scattering, layered clearcoat/metal materials, and live reflections of the damaged desktop.
- **Hybrid glTF mesh pipeline** (`src/mesh.rs`, `src/shaders/mesh.wgsl`): optional drop-in `.glb` meshes rendered
  with matching studio lighting, depth testing, and 128-bone GPU skinning.
- **Persistent 3D surface damage** (`src/shaders/decal.wgsl`, `src/shaders/scene.wgsl`): damage writes color, relief
  height, roughness, and heat into persistent textures; lighting only recalculates on dirty 64-pixel tiles.
- **Procedural audio engine** (`src/synth.rs`, `src/audio.rs`): **78 distinct SFX + 20 seamless loops** synthesized
  entirely in Rust at startup (no audio files shipped), with same-frame voice coalescing and smart voice stealing.

## Credits

The idea and the nine original classic tools come from *Desktop Games*, also known as *Stress Reducers* (2000),
by **Ing. Miroslav Němeček, Gemtree Software**. Thank you for the nostalgia and fun!

This is an unofficial fan tribute project. It is not affiliated with or endorsed by Gemtree Software or any
pop-culture IP holder. This repository contains no copyrighted assets, sprites, models, or audio recordings from any
original game: all built-in procedural models, shaders, and synthesized sounds were written from scratch.

## License

[MIT](LICENSE)
