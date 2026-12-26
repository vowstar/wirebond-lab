# Bond wire model

Use WireBondLab to compare parallel round wires above an infinite, perfectly conducting plane in a uniform dielectric. All wires share both terminals.

## Reading the results

At 1 GHz the default pair of gold wires has a 1 mm span and a 1.128 mm arc length per wire. Each wire has 0.734 nH of self inductance. Mutual inductance adds 0.226 nH, so the pair gives **(0.734 + 0.226) / 2 = 0.480 nH**. This is a 34.6% reduction from one wire.

| Setting | Meaning |
| --- | --- |
| Pitch | Centre spacing. Subtract the diameter for the gap. |
| Lead height | Distance from the lower wire centre to the plane. |
| Pad step | Height difference between wire ends. |
| Rise | Height above the upper end. Peak height equals lead height + pad step + rise. |
| Wire L | Arc inductance including the plane return and internal inductance. |
| Loop L | Adds the external inductance and mutual coupling of two vertical paths to the plane. R and C still cover the arc alone. |

Two cubic Bézier segments meet at a horizontal tangent 19% along the span from the die. The solver uses 16 chords per segment. The [ball and stitch bonds](https://www.murata.com/-/media/webrenewal/products/capacitor/siliconcapacitors/assemblynotepdf/assembly-wirebond.ashx?cvid=20240401014058000000&la=en-us#page=22) illustrate the ends. Footprints add no electrical terms and give no manufacturing clearance.

## Calculation

Equations use SI units and exp(jωt). For segments with unit tangents u and v, K integrates 1/R over both lengths. K′ uses the source image in the plane. Sum the following contribution over segment pairs for each external inductance entry.

```text
ΔLext = μ₀/(4π) [(ux vx + uy vy)(K − K′) + uz vz(K + K′)]
```

The [image current](https://edadownload.software.keysight.com/eedl/ads/2011_01/pdf/ccdist.pdf#page=234) reverses parallel to the plane and keeps its normal direction. For direct self terms, replace R by √(R² + a²), where a is wire radius. Use the same correction for self images of vertical paths touching the plane.

For each wire of length ℓ, use one uniform line charge. Average the potential over the receiving wire and invert the potential matrix P. For the resulting Maxwell matrix C, pair capacitance is −Cij for i ≠ j. At equal voltage the pair terms cancel. Sum all entries for the bundle.

```text
Pij = Σ(K − K′)/(4π ε ℓi ℓj)       C = inverse(P)
Cground,i = Σj Cij                  Cbundle = 1ᵀ C 1
```

Bulk resistivity ρ in Ω·m is 2.44e−8 for gold, 1.68e−8 for copper and 2.82e−8 for aluminium. The [round wire impedance](https://mspace.lib.umanitoba.ca/server/api/core/bitstreams/8ceb509a-aa7c-4888-8a0b-19ec532548d6/content#page=138) includes skin effect and internal inductance. Solve for current sharing at each frequency.

```text
δ = √(2ρ/(ωμ₀))                     q = (1+j)a/δ
Rdc = ρℓ/(πa²)                      Zint = Rdc q I₀(q)/(2 I₁(q))
Z = diag(Zint) + jω Lext            Zparallel = 1/(1ᵀ inverse(Z) 1)
R = Re(Zparallel)                   L = Im(Zparallel)/ω
```

## Frequency and export

A symmetric π network places Cbundle/2 at each end of Zparallel. Both ports use 50 Ω. The dashed curve starts at c/(10 D √εr), where D is the largest of current path length, array centre span and peak height. This is a screening limit.

| Export | Contents |
| --- | --- |
| CSV | Per-wire matrices at the selected frequency in Ω, nH and fF. The screen shows mΩ. |
| SPICE | Parallel π circuit with R and L fixed at the selected frequency. |
| S2P | Complex S parameters within the recommended band. |

## Accuracy

At 1 GHz, a single 30 µm PEC wire in air spanned 1 mm with both ends 100 µm high, a 120 µm rise and round vertical posts.

| Quantity | openEMS | WireBondLab | Difference |
| --- | ---: | ---: | ---: |
| External loop inductance | 0.7935 nH | 0.7526 nH | −5.2% |
| Capacitance | 26.288 fF | 20.836 fF | −20.7% |

The [openEMS fixture](../scripts/validate_openems.m) includes port and post charge. These differences apply to this geometry only. Use a field solver for pad and lead parasitics, finite returns, proximity effect, dielectric loss or radiation.
