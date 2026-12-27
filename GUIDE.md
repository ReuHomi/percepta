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
4. The three tabs above the canvas show the **illusion**, **original**, and **symmetric comparison**, from left to right. Press `F11` to hide the controls. Press `F11` or `Esc`, or click the picture, to return.
5. Use the highlighted button at the top right to export a PNG. The comparison tab exports the symmetric version. The original tab only changes the preview; it does not export the source image. Check the export mode at the bottom of the settings panel.

Try viewing from about half a screen width away, shifting your gaze between different parts of the image. Some viewers may not perceive motion.

## Adjust the image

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
- [Asymmetric output](figures/poster.png) and [symmetric comparison](figures/symmetric.png) share the same paths.
- [Circular flow](figures/manual.png) uses alternating directions on neighboring disks.

```sh
cargo run --release --locked -p percepta-core --example gallery -- target/gallery
cargo test --release --workspace --all-targets --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

The workspace separates the [rendering library](core), [desktop editor](desktop), and [command-line tool](cli). The [research notes](RESEARCH.md) distinguish the gallery experiments from features available in the editor.
