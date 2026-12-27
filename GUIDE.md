# Percepta user guide

[Overview](README.md) · [Korean README](README.ko.md) · [Research notes](RESEARCH.md)

> [!CAUTION]
> Repetitive patterns may cause eyestrain or dizziness. Stop viewing if you feel uncomfortable.

Percepta converts a photo or poster into colored ribbons. It produces a still PNG, not a video. All processing happens on your computer.

## Start on Windows

Install Rust 1.95 or later with Cargo, the MSVC build tools, and the Windows SDK. The desktop app uses OpenGL and looks for Malgun Gothic on Windows. The desktop interface and command-line messages are currently in Korean. The instructions below describe controls by location and function.

1. From the repository root, run `cargo run --release --locked -p percepta`.
2. Read the viewing warning. Once the example is ready, select the wide button on the left to open the sunset poster. The button on the right closes the app.
3. Drop a PNG, JPEG, or project JSON onto the window. Alternatively, use the first button next to the logo in the top bar. Both image dimensions must be between 256 and 4096 pixels.
4. In streamline mode the three tabs above the canvas show the **illusion**, **original**, and **symmetric comparison**, from left to right. Press `F11` to hide the controls. Press `F11` or `Esc`, or click the picture, to return.
5. Use the highlighted button at the top right to export a PNG. The comparison tab exports the symmetric version. The original tab only changes the preview; it does not export the source image. Check the export mode at the bottom of the settings panel.

Try viewing from about half a screen width away, shifting your gaze between different parts of the image. Some viewers may not perceive motion.

## Illusion Lab

Use the four buttons at the top of the right sidebar. The first opens the original streamline editor. The others start with built-in examples. Switching modes keeps the last settings for each mode during the session. The example button in the header resets the current mode. Save each project separately.

| Mode | Edit | Compare above the canvas |
|---|---|---|
| Café Wall · top right | Tile size, alternating row shift as a fraction of a tile, mortar width and gray level | Aligned rows. Toggle the horizontal guides to verify the lines. |
| Expanding ellipse · bottom left | Horizontal and vertical radii, dot spacing and edge softness | A sharp edge on the same grid. |
| Hybrid · bottom right | Use the first file button for the far image and the second for the near image. Adjust the blur radii and detail weight. Expand the alignment controls to translate, scale or rotate the near layer. | Switch between the blend, the aligned near source and the low-pass layer alone. Preview at full, quarter or one-twelfth width. |

The comparison condition is stored and exported. The guides, distance preview and near-source preview do not change the exported pixels. Dropping a single image into the main window starts a streamline project; use the layer buttons to replace hybrid inputs.

Measurements refer to a 1024-pixel-wide canvas. The hybrid fits each source to a 4:3 frame by center cropping, preserving aspect ratio. Transformed edges extend the nearest border pixel. Both blurs use a 1024 × 768 grid; larger outputs sample near detail from the source at export resolution. Smaller exports downsample the composite, so some fine detail can disappear.

Experiment projects use version 2 JSON. Keep both source images with the project; they are referenced by path, not embedded. Older builds cannot open these projects. The original streamline mode still writes version 1.

## Adjust the streamline image

| Control | What to try |
|---|---|
| Pattern size | Start at 1.4% of the shorter side. Larger patterns can be easier to see, but paths that are too short to fit a pattern disappear, leaving gray gaps. |
| Detail | Reduce the number of segmentation colors if a busy photo breaks into small patches. Broad, flat areas work well. A mask bypasses this control. |
| Flow | The three options, from top to bottom, follow boundaries, cross boundaries, or follow the long axis of each region. Try them on round, radial, or elongated shapes respectively. |
| Direction | Click a region in the normal editor view to reverse it. Click again to undo. This also works in the original preview. Changing segmentation or the mask clears individual reversals. The wide button under the flow options reverses all regions. |
| Advanced settings | Expand the section beneath the direction controls. Adjust pattern length relative to line width, gap width, hue rotation, or minimum region area. This is also where you load or remove a mask. |
| Output | Set the longer side to at most 8192 pixels. Output is an sRGB PNG. Choose physical dimensions and print resolution in your print software. Percepta does not convert to CMYK. |

### Masks and project files

Supply a mask with the same dimensions as the source. Pixels of exactly the same color connected horizontally or vertically form one region. Use a flat-color PNG with sharp edges. The mask defines boundaries; the **source image** supplies the colors. Soft edges and JPEG artifacts can create too many regions.

Use the button immediately to the left of the PNG export button to save a project. A project contains settings, a random seed, and paths to the image and mask. It does not embed the images. For a portable project, save the JSON alongside the images and move the whole folder together. Check stored paths before publishing a project.

Percepta opens earlier version 1 projects without modifying the original file. Saving writes the new `percepta-project` identifier. Save a copy if you still need to open the project with an earlier build.

## Command line

Run `cargo build --release --locked --workspace` from the repository root. The following PowerShell examples also run from the root. Replace `photo.jpg` and `mask.png` with your own files. Use fresh names for output files you want to keep.

```powershell
$cli = '.\target\release\percepta-cli.exe'
& $cli --help
& $cli poster.json -o sunset.png
& $cli photo.jpg --flow along --size 4096 -o art.png --save-project project.json
& $cli project.json --symmetric -o comparison.png
& $cli photo.jpg --mask mask.png --flow shape --flip 0,2 -o shapes.png
& $cli --manual --size 1536 -o circles.png
& $cli --rgb 30,60,160
```

### Experiment commands

```powershell
& $cli --experiment wall --tile 72 --offset 0.4 --mortar 4 --gray 120 --save-project wall.json -o wall.png
& $cli wall.json --control -o aligned.png
& $cli --experiment hole --radius-x 225 --radius-y 148 --spacing 36 --softness 1.3 -o hole.png
& $cli --experiment hybrid --far figures/moon.png --near figures/wings.png --low 14 --high 3 --mix 0.66 --x -8 --y 12 --zoom 1.1 --angle -5 --save-project hybrid.json -o hybrid.png
& $cli hybrid.json --size 2048 --mix 0.8 -o revised.png
```

Omit either hybrid path to use its built-in layer. Add `--control` to select the comparison condition or `--control=false` to restore the main condition. A saved project already specifies the mode. Use `--help` for numeric limits.

### Streamline options

| Option | Meaning |
|---|---|
| `--flow along`, `across`, `shape` | Follow the boundary, cross it, or follow the region’s long axis. |
| `--flip 0,2` | Set the list of reversed regions. The CLI counts from zero; the desktop labels start at one. |
| `--reverse` | Toggle the global direction relative to the loaded project. |
| `--width 0.014` | Set line width as a fraction of the shorter image dimension. |
| `--segment 4.4` | Set nominal pattern length in units of line width. |
| `--size 4096` | Set the longer side of the output in pixels. |
| `--rgb 30,60,160` | Print the selected palette slot and four RGB colors without rendering an image. |

## Reference images and tests

- [Poster project](poster.json) uses the built-in sunset, so no external photo is needed.
- [Sunset and butterfly](sunset-hybrid.json) loads two images from the adjacent `figures` folder. Open the JSON directly to try the alignment tools.
- [Asymmetric output](figures/poster.png) and [symmetric comparison](figures/symmetric.png) share the same paths.
- [Circular flow](figures/manual.png) uses alternating directions on neighboring disks.

```sh
cargo run --release --locked -p percepta-core --example gallery -- target/gallery
cargo test --release --workspace --all-targets --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

The workspace separates the [rendering library](core), [desktop editor](desktop), and [command-line tool](cli). The [research notes](RESEARCH.md) describe the perceptual questions behind each mode.
