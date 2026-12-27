<img src="assets/logo.png" width="128" align="right" alt="Logo: a hammer smashing a screen">

# Desktop Destroyer

Smash, burn, paint and infest a picture of your own desktop. A tribute to a classic Windows toy from 2000,
rewritten from scratch in Rust with ray-marched 3D tools, plus nine new and rather silly ways to ruin a computer.

![A wrecked desktop](docs/mayhem.jpg)

Nothing real is harmed: the program takes a picture of the screen, keeps it in memory only, and lets you destroy that.
The picture is never saved or sent anywhere. Press `Esc` and your desktop is back.

## Tools

Pick a tool in the title window, then change it at any time with the toolbar, the menu, the keyboard or the wheel.

![Title window](docs/title.jpg)

| Key | Classic tool | Keys | Silly tool |
|---|---|---|---|
| 1 | Hammer | Shift + 1 | Anvil |
| 2 | Chain-saw | Shift + 2 | Cream pie |
| 3 | Machine gun | Shift + 3 | Black hole (hold, then let go) |
| 4 | Flame-thrower | Shift + 4 | Bomb duck |
| 5 | Color-thrower | Shift + 5 | Cat paw |
| 6 | Phaser | Shift + 6 | Magnet |
| 7 | Stamp | Shift + 7 | Coffee |
| 8 | Termites | Shift + 8 | Plunger (hold, then let go) |
| 9 | Washing | Shift + 9 | Bowling ball (swing and let go) |

| Control | Action |
|---|---|
| Left button | Use the tool |
| Right button | Menu |
| `Tab` | Show or hide the toolbar, which steps aside while you smash |
| Wheel | Next or previous tool |
| `1`-`9`, `F1`-`F9`, numeric pad | Pick a tool, `Shift` for the silly ones |
| `Esc` | Quit |

![Close-ups](docs/tools.jpg)

## Build

Windows 10 or 11, a GPU with Vulkan or DirectX 12, and a recent stable [Rust](https://rustup.rs) toolchain:

```
cargo run --release
```

On the very first start the graphics driver compiles the shaders, so a tool may take a few seconds to appear.
Drivers usually keep the result for the next start.

Other modes:

| Command | Result |
|---|---|
| `--demo DIR [tool...]` | Plays the tools on a made-up desktop and writes pictures |
| `--bench [tool...]` | Measures frame times in 1920x1080 |
| `--sprite TOOL FILE` | Renders one tool alone on a transparent background |
| `--wav DIR` | Writes every synthesized sound as a WAV file |

Set `DESKTOP_DESTROYER_STATS=1` to print the average frame rate on exit.

## How it works

- **Tools** are signed distance fields, ray marched with soft shadows, ambient occlusion, layered materials and
  reflections of your damaged desktop. This is ray marching in a shader; no ray-tracing hardware is needed.
- **Damage** is painted once into two persistent textures, colour and relief. Lighting is only computed again for the
  64-pixel tiles that changed.
- **The tool in hand** is drawn into a texture and slid along with the mouse, so that the cursor stays fluid.
- **At rest** nothing is drawn at all.
- **Sounds** are synthesized when the program starts. There are no audio files.

## Performance

Measured in 1920x1080 on a laptop with integrated graphics (Intel Core 7 150U), other programs running:

| | |
|---|---|
| Frame time, median over the 18 tools | 1.4 to 6.7 ms (the target of 120 fps allows 8.3 ms) |
| Simulation | under 0.1 ms per frame |
| At rest | no drawing: 0% GPU, about 1% of one CPU core |
| Chain-saw running at 60 fps | about 12% of one CPU core, 35% GPU |
| Private memory | about 200 MB, graphics memory included |

The heaviest moments, such as many bomb ducks at once, can still go over 8.3 ms on such a machine.

## Credits

The idea and the nine classic tools come from *Desktop Games*, also known as *Stress Reducers* (2000),
by **Ing. Miroslav Němeček, Gemtree Software**. Thank you for the fun!

This is an unofficial fan project. It is not affiliated with or endorsed by the original author or Gemtree Software.
It contains no code, picture or sound from the original program: all models, textures and sounds were made anew.

## License

[MIT](LICENSE)
