[简体中文](README.zh-CN.md)

<p align="center">
  <img src="web/favicon.svg" width="88" height="88" alt="">
</p>
<h1 align="center">WireBondLab</h1>

<p align="center">3D bond wire modeling and parasitic analysis for IC packages</p>

<p align="center">
  <a href="https://vowstar.github.io/wirebond-lab/"><strong>Open in browser</strong></a> ·
  <a href="https://github.com/vowstar/wirebond-lab/releases/latest/download/WireBondLab.html">Offline HTML</a> ·
  <a href="https://github.com/vowstar/wirebond-lab/releases/latest">Desktop downloads</a> ·
  <a href="docs/model.md">Model notes</a>
</p>

![3D and top views of gold wires with a ball bond on the die and a stitch bond on the lead](https://github.com/user-attachments/assets/c01bda5e-4c62-4014-a7f7-01f9284addb1)

**How much inductance does a second wire save?** With the default pair of gold wires at 1 GHz, the answer is **34.6%**. Change the pitch and watch the mutual inductance and the parallel result move together.

WireBondLab runs the same Rust calculations on your desktop and in your browser. Design inputs stay on your device. For offline use, download `WireBondLab.html` and open it directly in a browser with JavaScript, WebAssembly and WebGL enabled.

## Explore a pair of wires

1. Select **Reset**. Drag the 3D view to rotate the wires. Choose **Side** to see why a 1 mm span takes 1.128 mm of wire.
2. Choose **Top** to see the round ball bond on the die and the flattened stitch bond on the lead. Vary **Pitch** from 50 to 400 µm. Watch **Adjacent M** and **Wire L**. Switch to one wire to check the baseline.
3. Choose **L**, **R**, **S11** or **S21** and click the plot to read a frequency. The dashed segment marks extrapolation.
4. Expand **Matrices & export** to copy a CSV matrix, a SPICE subcircuit at the selected frequency or Touchstone S2P data within the recommended band.

Click a number beside a slider to type a value. If you reset by mistake, choose **Undo reset** before changing a setting or the view. Resistance appears in mΩ on screen and in Ω in the CSV.

## Set the geometry

| Input | Default | Meaning |
| --- | --- | --- |
| Material and count | 2 gold wires | One to six identical wires in parallel, in gold, copper or aluminium |
| Diameter and pitch | 25 µm, 125 µm | Wire diameter and centre spacing |
| Span and rise | 1000 µm, 150 µm | Horizontal distance and height above the higher end |
| Pad step and lead height | 75 µm, 65 µm | Height difference between ends and lower wire centre above ground |
| Relative permittivity | 3.5 | Uniform dielectric around the wires |
| Frequency | 1 GHz | Sweep from 1 MHz to 100 GHz with 50 Ω ports |

## Read the result

For two identical wires with both ends connected in parallel, the equivalent inductance is

$$L_{\rm parallel} = \frac{L_{\rm self} + M}{2} = \frac{0.734 + 0.226}{2}\,\mathrm{nH} = 0.480\,\mathrm{nH}.$$

The default pair has 104.81 fF to ground, 28.04 mΩ DC resistance and 78.02 mΩ AC resistance at 1 GHz. **Include vertical port inductance** adds the magnetic contribution of ideal return paths at both ends. Resistance and capacitance still cover the wires alone.

The solver integrates over wire segments and their images in an infinite conducting plane. It solves for current sharing, includes skin effect in each round wire and uses a Maxwell capacitance matrix. A lumped π network gives the two-port response.

## Build

Use stable Rust, Python 3 and Trunk 0.21.14. The first command launches the desktop app. The remaining commands build the site and standalone file in `dist/`.

```sh
cargo run --locked -p wirebond-gui
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked
trunk build --release --public-url ./ --locked
```

## Tests and limits

Run `cargo test --workspace --locked`.

Use the model to compare electrically short wires over a continuous plane. It omits pad and lead parasitics, proximity effect, radiation and dielectric loss. In one [openEMS comparison](docs/model.md#accuracy) with a 120 µm rise and round posts, external inductance was 5.2% lower and capacitance was 20.7% lower than in the field solver. Check the actual return path and terminals in a full package model before sign-off.

## References and license

The [model notes](docs/model.md) give equations, assumptions and references. Parts of the interface, startup code and build scripts come from [SmithSphere](https://github.com/vowstar/smith-sphere).

Choose [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) for the source code. See [NOTICE](LICENSES/NOTICE) for bundled fonts and dependencies.
