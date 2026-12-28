# Custom 3D Models (.glb)

Drop any `.glb` 3D model into this folder using the tool's slug name to replace its procedural SDF with a real 3D mesh (rendered with PBR studio lighting and depth buffering in `wgpu`):

Examples:
- `pikachu.glb`
- `sackboy.glb`
- `sonic.glb`
- `kirby.glb`
- `ray-gun.glb`
- `portal-gun.glb`
- `monkey-bomb.glb`
- `chicken.glb`

Every `.glb` is automatically centered and normalized on load.
Note: `models/*.glb` is listed in `.gitignore` so local third-party 3D models are never committed to the public repository.
