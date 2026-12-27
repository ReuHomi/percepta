# Research notes · Four perceptual effects in still images

[Overview](README.md) · [Korean README](README.ko.md) · [Figure generator](core/examples/gallery.rs) · [User guide](GUIDE.md)

> [!CAUTION]
> Some figures use repetitive patterns or may appear to expand. Stop viewing if you feel uncomfortable.

**What would it take to design illusions from scratch rather than transform a photograph?** Percepta currently draws directional patterns from image regions and a flow field. But shifting tiles can make straight lines look tilted, and combining different spatial frequencies can put two pictures into one. Neither technique needs a flow field.

Sections 1–3 are **editable experiments in the desktop app and CLI**. The [lab guide](GUIDE.md#illusion-lab) explains how to vary the parameters and export a comparison. The cited papers motivate the designs. The parameter values below are our own; the figures do not reproduce the original stimuli or establish that the published results hold for these images. Section 4 proposes an observer test. Section 5 outlines possible extensions.

```sh
# From the repository root, regenerate 11 PNGs, including sources and comparisons.
cargo run --release --locked -p percepta-core --example gallery -- target/gallery
```

## 1 · Tilt: the Café Wall illusion

| Alternate rows shifted by half a tile | Same tiles, aligned |
|:---:|:---:|
| [![Gray mortar lines between staggered rows of tiles](figures/wall.png)](figures/wall.png) | [![Black and white tiles aligned in columns](figures/aligned.png)](figures/aligned.png) |

The gray lines are horizontal in both images. Check the two ends of a line against a straightedge. [Gregory and Heard (1979)](https://doi.org/10.1068/p080365) reported that the apparent wedge distortion depends on tile contrast, mortar width, and mortar luminance.

**Construction.** The square tiles have side length $a=64$ pixels. The mortar is $m=3$ pixels wide, and the row offset $\delta$ is either 32 or 0 pixels. For row index $r$, the binary tile value $b$ is:

$$
r=\left\lfloor\frac{y}{a+m}\right\rfloor,\qquad
b=\left\lfloor\frac{x+\delta(r\bmod 2)}{a}\right\rfloor\bmod 2
$$

Wherever $y\bmod(a+m)\ge a$, the renderer draws gray mortar instead of a tile. A [pixel-level test](core/tests/pipeline.rs) checks the rule in both conditions. **The test verifies that the lines are horizontal. Only an observer can report whether they look tilted.**

**Try it.** Vary the mortar width while keeping the row offset at 0.5. Toggle the horizontal guides and compare with aligned rows. The guides are a preview overlay, not part of the exported stimulus.

## 2 · Expansion: a dark ellipse with a soft boundary

| Dot grid with a soft edge | Same grid with a hard edge |
|:---:|:---:|
| [![A black ellipse fading into a dotted background](figures/hole.png)](figures/hole.png) | [![A sharply bounded black ellipse on the same background](figures/hard.png)](figures/hard.png) |

[Laeng, Nabil, and Kitaoka (2022)](https://doi.org/10.3389/fnhum.2022.877249) studied static patterns with a central ellipse and regularly spaced dots. For black holes, participants’ ratings of apparent expansion were associated with pupil dilation. Percepta does not measure pupils, and we have not tested whether that relationship holds for these figures.

**Construction.** With coordinates measured from the center, calculate an elliptical radius $r$ and smoothly vary the background multiplier $g$:

$$
r=\sqrt{(x/210)^2+(y/132)^2},\quad t=\mathrm{clamp}\left(\frac{r-0.43}{1.14},0,1\right),\quad g=t^2(3-2t)
$$

The comparison is black where $r<1$ and retains the dot grid elsewhere. We did not match the total light output of the two images, so this comparison cannot isolate the causal effect of edge softness. See the [ellipse generator](core/src/experiments.rs).

**Try it.** Keep both radii fixed and vary softness from 0 to 2. Zero produces the sharp comparison. The dot radius scales with the grid spacing. Whether a similar effect holds for arbitrary outlines such as letters or logos remains an open question.

## 3 · Distance: a butterfly up close, a crescent at a smaller scale

The two views below use **the same PNG**. Only the display width changes. Compare the fine lines on the wings in the larger view with the broad light and dark shapes in the smaller one.

<p align="center"><a href="figures/hybrid.png"><img src="figures/hybrid.png" width="640" alt="Fine butterfly contours superimposed on a bright crescent"></a> &nbsp; <img src="figures/hybrid.png" width="80" alt="The same hybrid image at a smaller scale"></p>

[Low-frequency source: moon](figures/moon.png) · [High-frequency source: butterfly](figures/wings.png) · [Compositing code](core/src/experiments.rs)

[Oliva, Torralba, and Schyns (2006)](https://doi.org/10.1145/1141911.1141919) combined spatial frequency bands so that different interpretations of an image dominate at different viewing distances. Alignment and perceptual grouping matter too. Resizing on screen is a convenient preview, not a substitute for a viewing-distance experiment.

**Construction.** Let $A$ be the moon, $B$ the monochrome butterfly, and $G_\sigma * I$ a Gaussian blur with standard deviation $\sigma$ pixels. We retain broad variations in the moon and subtract a blurred copy of the butterfly to extract its fine structure:

$$
H=\mathrm{clip}_{[0,255]}\left(G_{14}*A+0.66\,(B-G_3*B)\right)
$$

This example operates directly on 8-bit channel values. It does not use calibrated display output or linear-light compositing.

**Try it.** Open the [sunset and butterfly project](sunset-hybrid.json). Align the near layer by position, angle, and scale before adjusting the two blur radii and mixing weight. Switch between full, quarter, and one-twelfth width. For color sources the same calculation runs independently on each RGB channel.

## 4 · Rotation: does reversing the pattern reverse perception?

The [four-color renderer](README.md#how-it-works) controls path direction and lightness contrast. Two findings suggest why **the direction encoded in the image should not be treated as the observer’s answer**.

- [Otero-Millan, Macknik, and Martinez-Conde (2012)](https://doi.org/10.1523/JNEUROSCI.5823-11.2012) recorded eye movements and found a link between microsaccades, blinks, and perceived rotation. How an observer views the pattern is part of the experimental setup.
- [Atala-Gérard and Bach (2017)](https://doi.org/10.1177/2041669517691779) varied the two intermediate luminance levels and measured the physical rotation needed to cancel perceived rotation. Some combinations produced a weaker illusion in the opposite direction. The study’s **relative luminance** values are not numerically interchangeable with CIELAB **lightness**. Do not copy the percentages directly into the renderer’s L* slots.

**Proposed test.** Hold geometry constant and compare the normal sequence, its reversal, and symmetric fragments. Randomize presentation order, use neutral identifiers instead of informative filenames, and record clockwise, counterclockwise, none, or uncertain. Log display size, viewing distance, order, pattern width, and seed for each observer. Neither the layout score nor a matching file hash can substitute for an observer’s response.

## 5 · Proposed development order

| Priority | Feature | Implementation and evaluation |
|---|---|---|
| 1 | Mask procedural patterns | Test whether the wall or ellipse still works inside a letter or silhouette. Match area and contrast before comparing conditions. |
| 2 | Draw flow with a brush | Treat stroke directions as constraints on the field. Reuse the streamline integrator and palette code. Begin by reversing selected paths without changing their geometry. [Chi et al. (2014) on RAP shape texturing](https://doi.org/10.1007/s00371-014-0989-3) is a candidate for further reading. |
| 3 | Test recognition at different distances | Use saved two-layer projects with fixed blur radii and mixing weights. Ask which subject observers identify first at measured near and far distances. |
| 4 | Change meaning under rotation or reflection | [Visual Anagrams by Geng, Park, and Owens (CVPR 2024)](https://dangeng.github.io/visual_anagrams/) uses pretrained diffusion models to generate images with different interpretations under transformations. Treat this as a separate investigation because it requires model weights and an inference environment. |

Rotation needs paths, geometric patterns need coordinates, and frequency blending needs two source images. Keep those inputs distinct. The editor can share previews, comparisons, project storage, and PNG export across all three.

### Scope of the literature review

The main implementation draws on the text and equations in [Chi et al. (2008)](https://doi.org/10.1145/1360612.1360661). The additional references are a selection based on publication records and abstracts, the [full expanding-hole study](https://www.frontiersin.org/journals/human-neuroscience/articles/10.3389/fnhum.2022.877249/full), and the Visual Anagrams authors’ project page. Only the bibliographic record was checked for the 2014 shape-texturing paper. This is neither a systematic review nor a report of new observer data.
