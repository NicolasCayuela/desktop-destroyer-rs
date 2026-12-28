> [!WARNING]
> # 🚧 WORK IN PROGRESS 🚧
> **This project is actively under heavy development and currently has many rough edges, bugs, and unfinished features.**

<img src="assets/logo.png" width="128" align="right" alt="Logo: a hammer smashing a screen">

# Desktop Destroyer

Rust + `wgpu` tribute to *Desktop Games / Stress Reducers* (2000) with **80 3D tools** and synthesized audio.

![A wrecked Windows 11 desktop](docs/showcase.jpg)

## 80 Tools

| F1 Classics | F2 Everyday & Chaos |
|---|---|
| ![F1 Classics](docs/tab1.jpg) | ![F2 Everyday & Chaos](docs/tab2.jpg) |
| **F3 Weapons & Sci-Fi** | **F4 Pop Culture** |
| ![F3 Weapons & Sci-Fi](docs/tab3.jpg) | ![F4 Pop Culture](docs/tab4.jpg) |

## Controls

| Control | Action |
|---|---|
| Left click / hold | Use tool |
| Right click | Category menu |
| `Esc` | Launcher / quit |
| `←` / `→` / Wheel | Switch tool |
| `↑` / `↓` / `F1`–`F4` | Switch tab |
| `1`–`9`, `0` (`Shift` +10) | Pick slot |
| `Tab` | Toggle toolbar |
| `P` | Pack-a-Punch (or slide gun into top machine) |
| `R` / `Backspace` | Reset desktop |
| `Space` | Pause / freeze-frame photo mode |
| `S` / `F12` | Save clean PNG screenshot to `screenshots/` |
| `M` | Mute / unmute audio |

## Run

Windows 10/11 (Vulkan or DX12) + [Rust](https://rustup.rs):

```bash
cargo run --release
```

Optional local `.glb` overrides go in `models/<slug>.glb` (see [models/README.md](models/README.md)).

## Credits & License

Inspired by *Desktop Games / Stress Reducers* (2000) by **Ing. Miroslav Němeček (Gemtree Software)**.
Unofficial fan tribute — [MIT License](LICENSE).
