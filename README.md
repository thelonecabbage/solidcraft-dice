# SolidCraft Dice

![d4, d6, d8, d10, d100, d12, d20](docs-preview.png)

A [SolidCraft](https://github.com/tangency-labs/solidcraft) plugin that generates polyhedral dice:
**d4, d6, d8, d10, d12, d20 and d100** (percentile d10, 00–90). Numbers can be Arabic, Roman,
pips or your own SVG symbols, and engraved, embossed or inlaid (as a separate body for
two-colour printing). Dice can have rounded corners and framed faces.

Everything it makes is an ordinary SolidCraft feature: a box, one or two Split Body trims, a
fillet or sphere intersect, and one sketch plus extrude per number. You can open and edit any of
them afterwards. The output is not a mesh.

- Needs SolidCraft **0.70.0** or later (`min_host_version` in `plugin.json`).
- Runs sandboxed as a WebAssembly component (`craft:plugin@0.1.0`, capability `commands@0.1`).
- Needs no files, no network and no clock.

## Install

1. Build it (see below), or take `dist/solidcraft-dice-<version>.zip`.
2. Put the `solidcraft-dice` folder (holding `plugin.json` and `plugin.wasm`) in SolidCraft's
   plugins folder, or run `./build.sh --install`:

| OS | Plugins folder |
|---|---|
| Windows | `%LOCALAPPDATA%\SolidCraft\plugins\` |
| macOS | `~/Library/Application Support/SolidCraft/plugins/` |
| Linux | `$XDG_DATA_HOME/solidcraft/plugins/` (usually `~/.local/share/solidcraft/plugins/`) |

3. Restart SolidCraft and approve the plugin. It then appears as **Dice** in the Plugins menu and
   on the ribbon.

## Options

| Option | Default | Meaning |
|---|---|---|
| Die (`sides`) | d20 | d4, d6, d8, d10, d12, d20, d100 |
| Diameter | 16 mm | Size of the die, measured as *Size measured* says |
| Size measured | Across faces | Across faces (d4: base to tip), or across corners |
| Numbering style | Arabic | Arabic, Roman, Pips, Custom symbols (SVG) |
| Custom symbols | – | For Custom: one symbol per value, lowest first (see below) |
| Font | built-in | An installed font family or a `.ttf`/`.otf` path. Empty: Liberation Sans |
| Bold | off | Use the named font's bold face (the built-in font has none) |
| Number height | 45 % | Cap height as a share of the face's flat inscribed circle (inside the frame) |
| Number treatment | Engraved | Engraved, Embossed, Inlaid |
| Engrave depth / emboss height | 0.6 mm | |
| 6 / 9 marker | Dot | Dot, Underline or None. Only 6 and 9 get it, and only with Arabic numbering |
| Corner roundness | 1 mm | Fillet radius; with Sphere, how far each corner is shaved. 0 = sharp |
| Rounding style | Fillet | Fillet every edge, or Sphere (intersect with a sphere: tumbled look) |
| Frame width | 0 mm | Width of the raised border round each face, measured from where the flat starts |
| Frame height | 0 mm | How deep the face panel sits inside the frame |
| Frame corner radius | 0 mm | Rounds the panel's corners |
| Number arrangement | Conventional | Conventional, Sequential or Randomized |
| Random seed | 1 | The same seed always gives the same randomized die |
| d10 numbers | 0–9 | 0–9 or 1–10 |
| Rest on a face | on | Turns the die so a face lies on the XY plane, ready to print |
| Body name | `d20`, `d6`, … | |
| Die colour / Inlay colour | ivory / navy | Appearance only |

A frame needs both a width and a height; leave either at 0 for none.

### Arrangement

- **Conventional:** opposite faces add up to the same total (7 on a d6, 21 on a d20, 9 on a 0–9 d10,
  90 on a d100). On the d10 and d100 the odd values go round one tip and the even ones round the
  other, as on store-bought dice. The d4 is numbered at its corners: each face shows its three
  corners' numbers, each pointing to its corner, so the value is read at the top.
- **Sequential:** values run from the top face down, round the die.
- **Randomized:** a shuffle from *Random seed*. Opposite sums are not kept.

### Custom symbols

Give one symbol per value, lowest value first: 4 for a d4, 6 for a d6, 10 for a d10 or d100, and so
on. Any of these forms works:

- Whole `<svg>…</svg>` documents pasted one after another.
- One SVG path (`M 0 -10 L 9 8 L -9 8 Z`) per line. Filled regions become the symbol.
- One `.svg` file path per line.

Each symbol is scaled to the number height and centred on the face.

## Output

The die is one body (named after the die). Inlaid numbers add a second body, `<name> inlay`, that
exactly fills the engraved pockets: export both for a two-colour or multi-material print. The
plugin's reply lists the bodies, both sizes, the inradius, the number height used and the values
on each face.

Numbers that would not fit their face at the height asked are made smaller, and the reply's
`notes` say so.

## Build and test

You need Rust with the `wasm32-unknown-unknown` target and
[`wasm-tools`](https://github.com/bytecodealliance/wasm-tools):

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-tools
```

```bash
./build.sh            # dist/solidcraft-dice/ and dist/solidcraft-dice-<version>.zip
./build.sh --test     # + unit tests, solidcraft-cli plugin check, and plugin test on tests/*.json
./build.sh --install  # + copy into SolidCraft's plugins folder
```

- `cargo test` checks the maths with no SolidCraft at all: the face, vertex and edge counts of each
  solid, sizing, lay-flat orientation, opposite-face sums, the d10's odd/even split, number text,
  pip spacing and symbol parsing.
- `tests/*.json` are `solidcraft-cli plugin test` cases. They build real dice on the host and check
  the bodies, their total volume (within 2 %) and the reply. They cover every die and each option
  family, plus the input errors. Set `SOLIDCRAFT_CLI` if `solidcraft-cli` is not on your `PATH`.

## How it works

`src/layout.rs` works out the whole die before any command runs; `src/build.rs` then issues the
commands.

1. **Shape:** each die is the intersection of half-spaces `n · x ≤ ρ`, one per face, every face
   at the inradius ρ. The normals are:
   - d4: tetrahedron.
   - d6: the axes.
   - d8: the cube's diagonals.
   - d12: the icosahedron's vertices.
   - d20: the dodecahedron's vertices.
   - d10/d100: a pentagonal trapezohedron with normals (cos θ, sin θ, ±0.75), which gives a
     usual d10's proportions. A tilt of 0.5, the textbook dual of the antiprism, is over twice as
     tall as it is thick.

   Vertices, face outlines and edges are found from the normals. A box just round the die is
   trimmed by every face plane with Split Body, at most 12 planes per split.
2. **Rounding:** a fillet on every edge (picked at the edge midpoints), or an intersect with a
   sphere of radius `circumradius − corner roundness`.
3. **Frames:** each face's outline is inset by the fillet's setback plus the frame width, with
   rounded corners. It goes in as one SVG path, is extruded as a tool body, and one Combine cuts
   every panel.
4. **Numbers:** each number goes in a sketch on its face, with its own axes so the text is
   upright and its top points to a corner or tip. The sketch is extruded as a tool body. One
   Combine per treatment then cuts the tools (engraved), joins them (embossed), or cuts them and
   keeps them as the inlay. Pips, 6/9 markers and custom symbols go in as SVG in one call each.
   Batching like this keeps a framed, inlaid d20 at about 180 host calls, under the plugin
   limit of 256, and builds it in 6–8 s.

## Limits and notes

- The d100 is the percentile d10 (00–90), not a 100-sided "Zocchihedron". Pips aren't offered for
  it.
- Conventional layouts guarantee opposite sums. They don't reproduce any one manufacturer's
  exact layout, which goes beyond that rule on the d12 and d20.
- Text width is estimated from Liberation Sans proportions to keep numbers inside their faces. A
  much wider font may need a lower *Number height*.
- Sphere rounding that leaves no flat face, or a frame wider than the face, is refused with the
  largest value that fits. A fillet too large for the die is refused by SolidCraft's fillet.
- Embossed numbers on the face resting on the bed will need supports. Engraved and inlaid ones
  print fine there.

## License

MIT, see [LICENSE](LICENSE).
