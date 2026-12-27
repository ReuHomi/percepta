# Percepta

**English** · [한국어](README.ko.md)

**Can you draw the direction of motion in a still image?** Percepta is a Rust research project that turns photos and posters into ribbons of repeating color. Every image below is static. Nothing on this page animates the pixels.

**New in 0.2:** Create a Café Wall or expanding ellipse without a photo, or combine two images into a hybrid. All three [experiments](GUIDE.md#illusion-lab) are editable in the desktop app and CLI.

[Quick start](#quick-start) · [User guide](GUIDE.md) · [How it works](#how-it-works) · [Research notes](RESEARCH.md) · [Original paper](https://doi.org/10.1145/1360612.1360661)

> [!CAUTION]
> Repetitive patterns can cause eyestrain or dizziness. Stop viewing if you feel uncomfortable. Whether you see motion, and in which direction, depends on the observer and viewing conditions.

## 01 · One pattern, opposite directions

[![Twelve disks with concentric bands. The order of the colors reverses from one disk to the next.](figures/manual.png)](figures/manual.png)

The disks use a hand-defined circular flow field. Each neighboring pair follows the same four-color sequence in opposite directions. Try shifting your gaze between disks rather than staring at one point. The paper suggests starting at a viewing distance of roughly half the screen width. Click the image to inspect it at full size.

## 02 · One poster, two color arrangements

| Input · Sunset | Asymmetric pattern | Symmetric comparison |
|:---:|:---:|:---:|
| [![Flat shapes depicting the sun and hills](figures/source.png)](figures/source.png) | [![Colored bands following the outlines of the sun and hills](figures/poster.png)](figures/poster.png) | [![The same paths with symmetric color fragments](figures/symmetric.png)](figures/symmetric.png) |

Both outputs come from [the same project](poster.json). The regions, paths, palettes, and fragment lengths stay fixed. In the middle image, each fragment is split **A : B = 1 : 2**. On the right it is split **A : B : A = 1 : 4 : 1**. This preserves the total length of each color while removing the asymmetry within each fragment. It also changes the number of edges, so the comparison does not isolate asymmetry alone.

## Quick start

Use Rust 1.95 or later and Cargo. The tested build uses the Windows MSVC toolchain and Windows SDK.

```sh
git clone https://github.com/ReuHomi/percepta.git
cd percepta
cargo run --release --locked -p percepta
```

The desktop interface is currently in Korean. Drop an image onto the window, choose a flow along boundaries, across boundaries, or along the long axis of each region, then click a region to reverse it. Press `F11` for an image-only view. The [user guide](GUIDE.md) explains the controls and mask format.

For a language-independent starting point, run these commands from the repository root. Existing output files are replaced.

```sh
# Render the built-in poster and its symmetric comparison.
cargo run --release --locked -p percepta-cli -- poster.json -o result.png
cargo run --release --locked -p percepta-cli -- poster.json --symmetric -o control.png

# Supply your own photo and save the settings.
cargo run --release --locked -p percepta-cli -- photo.jpg --flow along --size 4096 --save-project project.json -o art.png

# Rebuild all 11 PNGs in the documentation, including the experimental figures.
cargo run --release --locked -p percepta-core --example gallery -- target/gallery
```

Input: PNG or JPEG, 256–4096 pixels on each side. Output: sRGB PNG, up to 8192 pixels on the longer side. Processing is local. Project JSON files store **paths** to source images and masks, so check them before sharing.

## How it works

Percepta is an independent implementation of the **Type IIa streamline method** described by Ming-Te Chi, Tong-Yee Lee, Yingge Qu, and Tien-Tsin Wong in [*Self-Animating Images: Illusory Motion Using Repeated Asymmetric Patterns*](https://doi.org/10.1145/1360612.1360661), *ACM Transactions on Graphics* 27(3), 2008. It is not the authors’ original code. Section and equation numbers below refer to their paper.

### 1. Keep the color order consistent along a curve · §4.1, Eq. (1)

A repeated asymmetric pattern (RAP) cycles through black (B), dark gray (DG), white (W), and light gray (LG) in a length ratio of 1:2:1:2. Let $s$ be the distance along the curve and $S$ the nominal period. When the dark and light fragments have equal lengths, the zero-indexed sequence is:

$$
P=(B,DG,DG,W,LG,LG),\qquad C(s)=P_{\left\lfloor 6(s\bmod S)/S\right\rfloor}
$$

For $S=60$ pixels, the four colors occupy 10, 20, 10, and 20 pixels. The optimizer can vary the dark and light fragment lengths independently, so their sum need not equal $S$ in the final image.

**Adding color (§5).** Convert the mean color of a segment to CIELAB under D65. Keep that color in the slot $k$ whose reference lightness in $L=(0,25,100,75)$ is closest to its lightness $L_0^{\ast}$. For the other slots, keep the reference lightness, rotate selected hue directions in the $(a^{\ast},b^{\ast})$ plane by 180° by default, and search for the highest chroma within the sRGB gamut. Here is the palette for RGB `(30, 60, 160)`:

![The same four colors arranged asymmetrically and symmetrically over 60 pixels](figures/rap.svg)

See [palette construction](core/src/color.rs) and [ribbon rendering](core/src/draw.rs).

### 2. Increase contrast between neighboring ribbons · §4.2, Eq. (2)

When similar colors line up across adjacent ribbons, they can merge visually into larger patches. The placement objective rewards lightness differences between a fragment $x$ and its neighbors $y$ on other streamlines:

$$
E_{\mathrm{fragment}}=\sum_{x\in X}\sum_{y\in N(x)}\bigl(L(x)-L(y)\bigr)^2
$$

Percepta approximates this objective with **samples along the curves**. It starts with the longest line, then favors lines with the most contact with completed ones. It tries both starting polarities and six candidate fragment lengths from $0.40S$ to $0.65S$ in steps of $0.05S$. If the total sampled energy drops below the initial score, it restores the initial layout. See the [optimizer and regression tests](core/src/fragments.rs).

### 3. Contrast the flow of adjacent regions · §6, Eqs. (3)–(4)

In long-axis mode, let $d_i$ be the unit principal axis of region $i$, $c_i\in\{-1,+1\}$ its orientation, and $w_{ij}$ the shared boundary length of two neighboring regions. The algorithm selects signs to maximize:

$$
E_{\mathrm{graph}}=\sum_{i\in R}\sum_{j\in N(i)}w_{ij}\arccos\bigl((c_i d_i)\cdot(c_j d_j)\bigr)
$$

Longer shared boundaries have more influence. Reversing every sign leaves the score unchanged. For up to 16 regions, the solver fixes one sign and searches all remaining combinations. For larger graphs, it runs a local search from 20 starting points. The two boundary modes do not use this objective. See [regions and vector fields](core/src/regions.rs).

**Neither objective measures perceived speed or illusion strength.** Both guide layout decisions.

## Differences from the paper

| Stage | Paper | Percepta |
|---|---|---|
| Segmentation | No specific segmentation method required | Bilateral filtering in Lab, seeded k-means++, and connected-region merging, or a user mask |
| Boundary flow | [Gradient Vector Flow](https://doi.org/10.1109/CVPR.1997.609299) per region | Gradient of a smoothed Euclidean distance map, rotated 90° clockwise in screen coordinates for tangential flow |
| Streamline placement | [Farthest-point seeding by Mebarki et al.](https://doi.org/10.1109/VISUAL.2005.1532832) | Grid-based distance updates and bidirectional RK4 integration. Discarding short paths can leave gray gaps. |
| Fragment placement | An arbitrary starting line, a nearby neighbor, and an overlap guide image | Longest line first, then nearest samples from each neighboring line within 1.5 line widths |
| Shape direction | Region skeleton | Principal axis of the region’s pixel coordinates, not a curved skeleton |

The analysis grid is at most 1024 pixels on its longer side. Larger exports redraw the curves at the requested resolution but cannot recover details lost during analysis. For a first image, try a poster with broad areas of flat color.

## Verification and further experiments

```sh
cargo test --release --workspace --all-targets --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

Tests cover reference palettes, color lengths on a straight line, opposing region directions, fragment energy, byte-for-byte PNG reproducibility in the same environment, masks, reversals, and in-memory UI frames. They do not replace native desktop interaction tests or controlled observer studies.

| Do parallel lines look tilted? | Does the center seem to expand? | What remains at a distance? |
|:---:|:---:|:---:|
| [![Café wall](figures/wall.png)](figures/wall.png) | [![Dark ellipse with a soft boundary](figures/hole.png)](figures/hole.png) | [![Crescent moon and butterfly](figures/hybrid.png)](figures/hybrid.png) |

Select a study at the top of the right sidebar, or try the following commands. The desktop app, CLI, and [gallery](core/examples/gallery.rs) share the same [renderers](core/src/experiments.rs). See the **[research notes](RESEARCH.md)** for comparisons, equations, and references.

```sh
cargo run --release --locked -p percepta-cli -- --experiment wall --offset 0.5 -o wall.png
cargo run --release --locked -p percepta-cli -- --experiment hole --softness 1.14 -o hole.png
cargo run --release --locked -p percepta-cli -- --experiment hybrid --save-project hybrid.json -o hybrid.png
```

All figures were created for this repository. It does not distribute the paper’s PDF, its illustrations, or third-party photos.
