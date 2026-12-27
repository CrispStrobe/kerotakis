# Held-out variants

Each case changes one thing about chemistry the bench already shows: another
substrate, another electrolyte, a dilution, a different acid. A model carries
over to the variant. A rule fitted to one experiment does not. These cases
measure which of the two a feature is.

`cases.toml` holds the scripts and what real chemistry does; `independent.toml`
holds a larger set written by a grader who wrote none of the models;
`foundations.toml` is a second such set, on concentrated solutions, boiling and
condensing, volumes, slow reactions and melts. The expectation
comes from the chemistry in `why`, never from the engine's output.
`author.toml` holds variants written by whoever wrote the models (rule 2), so
they guard against regressions and do not count as held out.

`vessel` is the number of the vessel the amounts and the temperature are read
from; without it, v1. Amounts normally count what remains in the vessel.
With `include_surface_export = true`, they also count that species lost from
its free surface. A script ending in a balance reading can check
`balance_with_surface_g` against the reading plus all such losses in grams.
Neither check adds back boiling or vapour carried away in bubbles.

- `status = "holds"`: must pass.
- `status = "known-gap"`: must still **fail**. When a change makes it pass, the
  test says so and the case is promoted to `holds` in the same change.

Rules:

1. Never edit an expectation or a script to fit the engine. Correct one only
   from the chemistry, with the reason in the commit.
2. Whoever writes a model does not choose its held-out variants. Add new ones
   before the fix, or have someone else add them.
3. A `known-gap` is a coverage limit, not a pass. Report both counts.
4. Do not tune a parameter against these cases. If one was used for fitting,
   replace it with a new variant.

Run: `cargo test -p kerotakis-cli --test suite heldout:: -- --nocapture`
