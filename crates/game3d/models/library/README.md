# The model library

Reusable 3D models, one Python module a subject, built by `../build.py` like every other model. `kit.py` has the
pieces (walls with openings, windows, shop fronts, signs, awnings, roofs, tables...), `bakery.py` is the example to follow, and
`crates/client/src/library.json` is the catalogue: written by the build, one card a model.

```
python crates/game3d/models/build.py row_bakery row_bakery_people      # writes assets/models/<name>.gltf and .bin, and the card
python crates/game3d/models/preview.py /tmp/x.jpg row_bakery row_bakery_people --view=front,close   # then look at the picture
```

## Rules for every model

- Blender axes while you model: metres, Z up, the front faces **-Y**, the origin is on the ground. For a building it is in the
  middle of the front wall (y = 0 is the wall, y > 0 is inside, y < 0 is the street). For a prop, the middle of its footprint.
- Looks: real-world sizes and proportions, clean and a little worn. Realistic, not cartoonish. Depth sells it: recess windows,
  add sills, frames, trims, bolts, hinges, pipes, vents. No bare flat wall larger than about 3 m, no floating or half-sunk things.
- Two faces must never lie in the same plane at the same place (they flicker): keep them 5 mm apart, 2 cm if seen from afar.
- Nothing hollow: from the street nobody may look into an empty or unlit inside, or see a wall that is missing its back.
- Triangles are money. A house up to 12,000, a shop floor up to 16,000, a vehicle up to 8,000, a robot up to 5,000, a prop
  up to 2,500; build.py prints the count. Use bevel=0 for small and far things, few segments for thin cylinders (6 to 10) and small
  spheres (6 to 8), and `kit.letters` for all text (small sizes come out flat and light by themselves).
- Materials: the names in build.py (`TEXTURED` real textures for large surfaces, `FLAT` plain colours, `GLOW` lights, `glass`). A module may add up to
  five colours of its own in `FLAT`, named `<module>_...`. Every extra material is one more thing to draw: at most 16 a model.
- `glass` is see-through and pale: use it only for panes with something lit behind them. Upper windows use `window` (dark, shiny).
- What is solid: call `kit.solid(...)` for all that a pedestrian would bump into below 2.2 m: few, simple upright boxes, as tight as
  the thing itself. What has no solid is walked through; a solid where nothing stands is an invisible wall. Both are bugs.
- What moves is made inside `with part("move_<way>_<something unique>", pivot):`, at most 4 a model, and never inside `kit.placed`.
  The ways: `turn` (round and round about the vertical), `wheel` (round about X, for wheels and rollers), `slide` (0.35 m to and fro along X),
  `nod` (tips to and fro about X), `bob` (up and down 0.1 m), `blink` (comes and goes).
- Words are in English. The humour is dry satire of start-ups and AI: short, readable from the pavement (letters 0.12 m or more; signs
  over shops 0.5 m or more), funny because it is nearly true. No real companies, products or people.
- No random numbers without a fixed seed.
- `MODELS` gives each model a short, factual description: people choose from the catalogue by it. Write helper functions with parameters
  when a thing could be wanted again in another size or colour.

## A shop on Runway Row

The house `row_<shop>`: 16 m wide (x from -8 to 8), 18 m deep (y from 0 to 18), its neighbours touch both sides. It leaves the ground floor open for the
tenant: x from -7 to 7, z from 0 to 4.1, y from -1.6 to 3.4 (put a dark wall at y = 3.6 and a floor over it, as in bakery.py). Piers, bands and
everything else of the house stay out of that space. Nothing of a house hangs lower than 4.15 m over the pavement or further out than 1.2 m.

Three tenants fill the hole, one at a time: `row_<shop>_people` (a loved shop run by people, warm light), `row_<shop>_closing`
(its last weeks: half empty, notices, boxes) and `row_<shop>_ai` (what moved in: colder light, screens, robots). Each has its shop front with a glass door,
a lit room behind it (3 m deep, enough to believe in), a big sign, and one or two things on the pavement. `kit.person` marks up to two places where
the game puts its own people (`_people`: two, `_closing`: one or two, `_ai`: none, or one lost customer).
