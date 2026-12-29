# Constants checked against their sources (2026-12-23)

This continues [the check of 2026-12-22](constants-checked-20261222.md) for the data files added with the general models for concentrated electrolytes, liquid mixtures, salt melts and solubility. All numbers were read on page images, not from recognised text. Every source is a publication of the United States government or appeared in the United States before 1931.

## Strong electrolytes (`data/solutions/electrolyte-solutions-v1.toml`)

| rows | source | what is read | how it was compared |
|---|---|---|---|
| 25 boiling curves | Smithsonian Physical Tables, 7th ed. (1920), Table 226, p. 210 | grams of salt in 100 g of water and the rise of the boiling point | against the vapour-pressure rows for the same salt, a different author |
| 36 vapour-pressure rows | the same, Table 182, pp. 181-182 | lowering at 100 °C, mmHg, at 0.5 to 10 mol in a kilogram of water | against the boiling curves |
| boiling of sulfuric acid | International Critical Tables III (1928), p. 303 | boiling point against mass percent | one source only |
| 30 heats of dilution | NBS Circular 500 (1952), Series I, page with each row | heat of formation in stated moles of water and at infinite dilution, 25 °C | the infinite-dilution value against the registry's ions |

### Warming a solution, and sugar

| rows | source | how it was compared |
|---|---|---|
| heat capacity of NaOH, KOH, HCl, H2SO4, NaCl and KCl solutions, 18 to 20 °C | International Critical Tables V (1929), p. 115 | the salt's share, solution less water, falls smoothly towards dilution |
| the same for CuSO4 and ZnSO4 | Smithsonian 1920, Table 248, p. 228 | one source |
| boiling point of sucrose solutions, 50 to 1600 g in 100 g of water | NBS Circular C440 (1942), Table 145, p. 695 | at 50 g the count of particles gives the same 0.75 K |

Two very weak potassium hydroxide solutions were left out: there the last printed digit is worth more than the whole effect. The heat capacities are used at every temperature as measured near 20 °C. An ion pair without a row still adds nothing.

### Carbonate beside sodium, and lye past its fit

`wateq4f.dat` and `minteq.v4.dat` pair sodium with carbonate (log K 1.27). That puts the buffer of 0.025 mol/kg each of sodium hydrogen carbonate and carbonate at pH 9.87. The National Bureau of Standards certified 10.012 (Staples and Bates 1969). The current `phreeqc.dat` of the USGS, shipped beside them, has no such pair and gives 10.02, so both take its two pairs with hydrogen carbonate.

The parameters for caustic soda and caustic potash are fitted to 6 and 5.5 mol/kg. Beyond that the pH follows the boiling points and heats of dilution above through the Gibbs-Duhem relation, up to 16 mol/kg and between 0 and 50 °C. The note at the bench calls it good to about 0.2. That figure is a judgement from how the two alkalis compare with commonly quoted activity coefficients, not a fitted error. Mixtures, and alkalis without both kinds of measurement, are still refused.

## Liquids and their mixtures (`data/solutions/liquid-mixtures-v1.toml`)

| rows | source | how it was compared |
|---|---|---|
| density of water, -10 to 250 °C | Smithsonian 1920, Table 106, p. 120 | against the equation of Tanaka et al. (2001) between 0 and 40 °C |
| expansion of ethanol, methanol, bromine, sulfuric and hydrochloric acid | the same, Table 241, p. 221 | shape only; the level is the registry's own density |
| density of six organic liquids | International Critical Tables III, pp. 28-29 | against the registry: acetone 0.7844 and 0.7845 g/mL, bromoethane 1.4602 and 1.46 |
| ethanol and water | Smithsonian 1920, Table 109, pp. 124-125 | identical to International Critical Tables III, p. 118 |
| methanol, isopropanol, acetone with water | Smithsonian 1920, Table 110, p. 126; International Critical Tables III, pp. 112, 120-121 | both ends against the pure liquids |
| heats of mixing with water | International Critical Tables V (1929), pp. 159-160 | ethanol at its maximum interpolates to 735 J/mol at 25 °C |
| heats of mixing of 33 organic pairs, and glycol with water | International Critical Tables V, pp. 154-157 (Table 3) | point by point against their neighbours; five pairs against Table 4 below |
| heats of mixing of eight pairs, given as joules a gram | the same, pp. 157-158 (Table 4) | five more pairs stand in both tables, from different laboratories at 14 to 18 and at 25 °C. Table 4 against Table 3: chloroform with ether 2 to 8 per cent less, ethyl acetate with ether 7 to 18 less, chloroform with benzene 12 to 23 less, chloroform with acetone 13 to 22 more. Ethyl acetate with benzene, 0.1 kJ/mol in all, is up to twice as much. The rows of Table 3 at 25 °C are used |
| heat of mixing 1-propanol with water | the same, pp. 159-160 (Table 6) | |
| heats of mixing of four fatty acids with water | the same, p. 159 (Table 5, kilojoules a mole of acid) | smooth from point to point. Formic and acetic acid have no temperature printed. For thin acetic acid a second laboratory in the same table gives 1.1 kJ/mol given off, not 0.45 |
| 1-propanol, glycerol, formic and acetic acid with water | International Critical Tables III, pp. 119-124 | pure ends against the registry |
| tert-butanol and ethylene glycol with water | the same, p. 112, formulas | pure ends against the registry |

Left out: two ethanol and ethyl acetate rows that the table itself questions, glycol with 30 mole per cent of water, and one 1-propanol value, all far off their neighbours.

A heat measured at one temperature is used at all of them. Acetone with water was measured at 15 °C; nearer 25 °C it should be somewhat smaller. Two organic liquids are taken to keep their volume; that is an assumption, not yet set against a source.

UNIFAC, which gave the heat of acetone with water until 2026-12-27, was set against these pairs at equal moles: 0.25 kJ/mol for benzene with cyclohexane (measured 0.82), 0.60 for ethanol with acetone (1.13), none for cyclohexane with hexane (0.27).

## Salts melting (`data/solutions/salt-melts-v1.toml`)

Melting points and heats of fusion come from the JANAF Thermochemical Tables, 2nd ed., NSRDS-NBS 37 (1971), and for NaNO3, KNO3, BaCl2 and SrCl2 from International Critical Tables V, p. 131. Melting diagrams come from International Critical Tables IV (1928), pp. 66-70.

| salt | heat of fusion used, kJ/mol | the other table read | remark |
|---|---|---|---|
| NaF | 33.35 | 32.71 | |
| KF | 27.20 | 26.3 | |
| CaCl2 | 28.54 | 25.21 | 12 % apart |
| PbCl2 | 23.85 | 24.3 | |
| NaCl | 28.16 | 30.2 | already in the engine |
| KCl | 26.28 | 23.1 ± 3.7 | already in the engine |
| NaNO3, KNO3 | 16.1, 10.8 | none | the page prints the two melting points the wrong way round (333 °C beside NaNO3, 308 °C beside KNO3); the heats were taken as printed |
| the others | see the file | none | one source |

The model has one interaction energy per pair and phase, worked out from the measured points when the file loads. What is an estimate and not a measurement:

- For NaNO3 with KNO3, NaBr with KBr, and NaOH with KOH no unmixing temperature of the crystals was found. The melt's own interaction is set to -2 or -3 kJ/mol there, after the sodium and potassium chlorides. For the two pairs with one shared cation or anion of similar size (KCl with KBr, NaCl with NaBr) it is set to zero.
- The hydroxides measured were technical ones, with carbonate and water in them.
- A pair missing from the file counts as ideal.

## Bromine

| constant | value | source |
|---|---|---|
| boiling point and heat of vaporisation | 332.62 K, 29.64 kJ/mol (7.084 kcal) | JANAF, 2nd ed., Br2 |

## Solubility from 0 to 100 °C (`data/solutions/solubility-v1.toml`)

24 salts from Smithsonian Physical Tables, 7th ed. (1920), Table 165, pp. 169-170, in grams of the dry salt per kilogram of water at every ten degrees. Nothing is fitted; between two temperatures the logarithm is interpolated.

Only salts are listed whose saturation the equilibrium databases have wrong or do not know. Potassium and sodium chlorate and sodium pyrophosphate are in the table and were left out, because the engine has no ion for them.

A second set comes from Seidell, *Solubilities of Inorganic and Organic Substances*, 2nd ed. (1919), read from the page images because the scanned text garbles the columns. Where the crystals hold water that the shelf does not have, the row names the dry salt, and the comment beside it says so.

Two solids of the first set went back to the databases when ammonium brines were modelled there (#1007): ammonium sulfate and ammonium hydrogen carbonate. For potassium dichromate the table has nothing between 20 and 40 °C, where the curve bends; the value at 30 °C, 181.3 g/kg, is Koppel and Blumenthal's (1907, Seidell p. 528), and Le Blanc and Schmandt (1911, p. 529) have 179. Without it the interpolation gave 196. A held-out case led to the gap; the two measurements decided the value.

Where ice and a salt have a measured common crystallising point (`cryohydrate.rs`), the row runs on to it below 0 °C.

## Heat capacity of solutions (`data/solutions/electrolyte-solutions-v1.toml`)

International Critical Tables, vol. V (1929), pp. 122-124, for 56 salts and nitric acid, beside the six rows of p. 115. The values are the printed ones, or the page's own equation over the range it is given for. What goes into the model is the difference between the solution and its water.

| left out | why |
|---|---|
| magnesium bromide | takes four times as much from its water as magnesium chloride |
| iron(II) sulfate below 10 % | the three weak solutions fall out of line with the seven strong ones |

Check: 45 % ammonium nitrate 2.45 J/(g·K). With the heat of formation in that much water (NBS 500) equal masses of the salt and water, mixed at 25 °C, end near -14 °C by hand and at -12.5 °C on the bench. The measured mixture of Smithsonian Table 227 (60 g in 100 g of water, from 13.6 °C to -13.6 °C) is not reached: the bench has no loss to the glass and the air while the salt dissolves, and goes to the ice point.

## Density of solutions (same file)

Smithsonian Physical Tables, 7th ed. (1920), Table 108, pp. 122-123, for 58 salts, acids and alkalis from 5 to 60 %, turned into the room an equivalent of the solute takes. Below the weakest solution of a row the ion volumes of the databases take over. They were fitted up to 6 mol/kg and were held there, which made 40 % potash 1.44 g/mL; it was weighed as 1.417.

| left out | why |
|---|---|
| calcium bromide 25 % (2.250), potassium ferricyanide 15 % (1.070) | misprints by their neighbours |
| copper(II) chloride | the room its ions take falls and rises again, as in no other salt |

The litres of the bench are those of the whole solution since 2026-12-24. What was measured per litre of liquid (rates, absorbances, conductance) uses them. What settles between the water and something else keeps the volume of the water alone: gases by Henry's law, triiodide, adsorption, bisulfite adducts, solubility products outside the databases. Dissolved gases without an ion volume are given 34 mL/mol, an estimate: carbon dioxide, oxygen and nitrogen all lie near it, and a saturated liter holds a few hundredths of a mole at most.

The milk culture's constant was solved for the 89.61 mL of water in 100 mL of milk. The serum with its salts is up to 0.8 % more, so the culture is that much slower than the citation, less than the third figure of the constant.

## Heats of dissolution for five solids of `pitzer.dat`

The file gives slaked lime, baking soda, washing soda, potassium hydrogen carbonate and boric acid a solubility at 25 °C and no change with temperature. The heat of each reaction now stands beside it, as the difference of heats of formation from the NBS tables of 1982 (single values; the ions are the engine's own).

In the two other databases slaked lime was written as dissolving in acid. The same constant is now written with hydroxide, because the heat of neutralising water, which the other form contains, changes by a fifth up to 90 °C. As a check that went into nothing: 0.085 g of slaked lime dissolve in 100 g of water at 90 °C, and the engine now gives 0.085, against 0.059 with the old form of the reaction.

## Colour of copper(II) in water

| constant | value | source |
|---|---|---|
| molar absorptivity of Cu²⁺, 405 to 705 nm | 0.0262 to 6.98 L/(mol·cm) in 16 bands | NBS Letter Circular LC 1017 (1967), Table 4, p. 14 |

The table gives the absorbance of 20.000 g/L copper sulfate pentahydrate in dilute sulfuric acid every 10 nm. Each 20 nm band of the bench takes the mean of the two readings 5 nm to either side. The smooth curve it replaces had no source and was too strong at both ends. Where blue-green ends and blue begins for a solution is a choice of words, set so that this spectrum reads blue at every dilution.

## Minerals the strong-solution database does not list

`pitzer.dat` has no barium, strontium, manganese or iron carbonate, so in a strong solution they had nothing to stay solid as. Such a solid now keeps the reaction and constant that `wateq4f.dat`, or else `minteq.v4.dat`, gives it, but only when it dissolves to ions both files write the same way and has no measured solubility here. The constant was fitted beside another activity model, so it is a borrowed value and not a calibrated one.

## Molecules: solubility curves, volumes, heats of dissolving (2026-12-24)

| substance | constant | source |
|---|---|---|
| sucrose, glucose, fructose | solubility, 0 to 100 °C | NBS Circular C440 (1942) |
| urea, malic, oxalic, citric acid, iodine | solubility against temperature | ThermoML deposits (NIST) and Seidell 1919; each row of `data/solutions/solubility-v1.toml` names its own |
| borax | solubility, 0 to 100 °C | U.S. Borax data sheet (9/2024), the values the bench had before |
| CO₂, NH₃, H₃BO₃ and six other dissolved molecules | room they take in water | `-Vm` in `phreeqc.dat` |
| citric, malic, tartaric acid | 17.5, 21.8, 15.2 kJ/mol | Apelblat and Manzurola 1986, less the heat of the first proton |
| glucose, fructose, galactose | 10.85, 10.08, 17.14 kJ/mol | Goldberg and Tewari, J. Phys. Chem. Ref. Data 18 (1989) 809, Table 11 |
| sucrose and nine more organic solids | −3.3 to 35.5 kJ/mol | International Critical Tables, vol. V (1929), pp. 148-150 |
| boric acid (solid), borate | formation −1094.33, −1058.20 kJ/mol | NBS Technical Note 270-3 (1968), Table 28(3) |

The registry's 54.5 g (urea) and 55.8 g (malic acid) per 100 mL were per cent of solution read as grams per 100 mL of water. The curves replace them.

`pitzer.dat` and `minteq.v4.dat` write a zero where they have no heat of reaction. Such a zero is no longer taken for a measurement where formation enthalpies give the value: borate from boric acid takes 14.1 kJ/mol. How far the borates form at another temperature was fixed by the same zeros in `pitzer.dat`; it now has 13.49 kJ/mol for borate (`wateq4f.dat`) and 29.4 kJ/mol for the ion of three (`minteq.v4.dat`). For the ion of four nobody states a heat: 26.98 kJ/mol, twice the first, is an estimate.

The abstract of Apelblat and Manzurola was read as a search index quotes it, the paper itself was not opened. The critical tables of 1929 give 22.6 (citric), 13.8 (malic, the natural form) and 14.4 kJ/mol (tartaric) for comparison.

## Density of melts (2026-12-24)

| substance | constant | source |
|---|---|---|
| molten salts | ρ = a − bT between the measured temperatures | Janz and others, NSRDS-NBS 15 (1968), Table 176 |
| sulfur, copper, iron, sodium, potassium, tin, zinc, silver, lead | ρ of the liquid metal or element | Smithsonian Physical Tables, 7th ed. (1920), Table 95 |

A melt had the density of its solid. Molten sodium chloride is more than a quarter lighter than the crystal, 1.55 against 2.17 g/mL. Outside the measured temperatures a melt keeps the value of the nearer end, and a substance without a row keeps its solid's density.

## Gases at the boil, and sulfide in water (2026-12-24)

| quantity | constant | source |
|---|---|---|
| gases driven out by steam | Henry coefficients at 25 °C and their temperature terms, already in `properties.rs` | Sander 2015; NIST WebBook for SO₂ and H₂S |
| HS⁻ ⇌ S²⁻ + H⁺ | log K −17.3, 49.4 kJ/mol in both databases (`wateq4f.dat` had −12.918) | `minteq.v4.dat`, which cites NIST database 2.1.1 |

The Henry coefficients are carried from 25 to 100 °C by one constant heat. For carbon dioxide that gives 0.0067 mol/(L·atm) at the boil; how far off it is matters little, because the gas leaves with the first bubbles either way. For ammonia the relative volatility against water comes out as 16.

`wateq4f.dat` and `minteq.v4.dat` hold ten reactions marked `-no_check`, all polysulfides or their copper and silver complexes. `HS⁻ = S₅²⁻ + H⁺` leaves four sulfurs out: the constant is for a solution in contact with solid sulfur. Without any, the solver still made them, and 0.38 mol/kg sodium sulfide read as 0.003 % hydrosulfide. They are left out. Sulfur dissolving in sulfide to a yellow solution is not modelled.

`docs/sulfide-coverage-20261119.md` describes the two databases as they were.

## Acids at the boil (`data/solutions/acid-vapour-v1.toml`, 2026-12-24)

| what | value | source |
| --- | --- | --- |
| HCl over 6 to 40 % acid | partial pressures of acid and water | International Critical Tables, vol. III (1928), p. 301 |
| HNO₃ over its solutions | partial pressures of acid and water | same, pp. 304-305 |
| acetic acid and water | boiling point, liquid and vapour at 760 mmHg | same, p. 310 |
| heats of leaving | gas less dissolved acid | NIST Chemistry WebBook, single values |

Transcribed from the scanned pages and read against them. Not used to make the rows, and met by them: the mixtures that boil unchanged, 20.2 % at 108.6 °C for hydrochloric acid and 68 % at 121 °C for nitric acid. Rayleigh's law put through the same rows outside the engine gives, for 10 g of HCl in 90 mL of water boiled down to 2.107 mol of water, 0.2225 mol of acid left (engine 0.2236); for 40 g of HNO₃ in 60 mL down to 1.017 mol, 0.4062 (0.4068); for 5 g of acetic acid in 100 mL after 180 kJ, 0.039 mol gone (0.0390).

Beside salts the acid's vapour is read at the ionic strength of the whole solution, which is an estimate; above the strongest row it no longer grows.

## Oxalic acid dihydrate (2026-12-24)

Seidell's ten solubilities from 0 to 90 °C, solved as acid, hydrogen oxalate and oxalate with this route's constants, give log K = 58.1467 − 4061.453/T − 20.27729 log₁₀ T with none off by more than 0.012. At 25 °C that is −5.650; the solubility of Apelblat and Manzurola had given −5.64 independently.

## Solubility of 21 more salts (`data/solutions/solubility-v1.toml`, 2026-12-24)

| salts | value | source |
| --- | --- | --- |
| carbonate of lithium; fluoride, dihydrogen phosphate, phosphate, oxalate, disulfite, sulfide and acetate of sodium; bromide, both hydrogen phosphates, oxalate and thiocyanate of ammonium; magnesium, nickel nitrate; zinc, copper chloride; cobalt sulfate; lead acetate; silver sulfate | moles of anhydrous salt in 1000 g of water | International Critical Tables, vol. IV (1928), pp. 216-252 |
| nickel chloride and sodium hydroxide above their last reading | same | same |
| ammonium iron(II) sulfate | grams of anhydrous salt in 100 g of water | Seidell, 2nd ed. (1919), p. 67 |

Transcribed from the scanned pages. The compiler of the critical tables gives rounded values for many salts and asks the reader to interpolate; the row of copper chloride says where that was done. Where a hydrate is missing from the shelf the row names it, and what comes out is the nearest crystal the registry has.

Beyond the last reading the logarithm keeps the slope of the last two, up to 150 °C. This is an extrapolation; it decides at what strength a boiling solution is full, above 100 °C.

The temperature above which a hydrate no longer comes out is the lower of its melting point in the registry and the point where its saturated solution holds no more water for each salt than the crystal does.

## Liquids that do not mix with water (`data/solutions/water-immiscible-v1.toml`, 2026-12-25)

| what | value | source |
| --- | --- | --- |
| solubility in water of 32 liquids, and of water in them where measured | per cent by mass, at one or several temperatures | International Critical Tables, vol. III (1928); Seidell, 2nd ed. (1919); single facts from the ILO safety cards and the US Coast Guard's CHRIS sheets |
| ethanol that makes half a gram of the liquid and half a gram of water one solution | grams, at 0 °C | Bonner (1910), in Seidell |
| iodine, chloroform/water | 130 at 25 °C (126 to 135 over a tenfold range) | Herz and Kurzer (1910), in Seidell, p. 333 |
| caffeine, chloroform/water | 21.1 | Marden (1914), in Seidell, p. 187 |
| acetic acid, diethyl ether/water | 0.55 at 18 °C | de Kolossovsky (1911), in Seidell, p. 13 |

Estimates, and how far off they are where a measurement exists:

- For a liquid without a reading of Bonner's the ethanol follows from its solubility in water, through a curve laid through eleven of his liquids. Nine lie within a quarter of it; for benzaldehyde and isobutanol the curve asks for half as much again as was measured.
- How the ethanol changes with the proportions of liquid and water is the mean over his series. Twelve readings at other proportions than equal parts lie within 20 % of what the two together give.
- Methanol, acetone, acetic acid and the other liquids that mix with water count as ethanol, gram for gram. Nothing was found to check that against.
- Several organic liquids in one layer each dissolve in the water by their share of the layer (Raoult).

Not covered: salts, which drive the liquids further apart; the water an organic layer takes with it through the stopcock; and what is dissolved in a layer for which no coefficient was measured. That last one is said in the beaker, and everything then counts as dissolved in the water.

## Mixtures that boil together (`co_boiling.rs`, 2026-12-25)

Each liquid adds its own vapour pressure times its activity, and the pot boils where the sum meets the air. For water and a liquid that does not mix with it, the two measured solubilities fix van Laar's equation; other mixtures use the group model (UNIFAC). The lowest-boiling mixtures with water that Lecat measured (1918, in International Critical Tables, vol. III, p. 318) took no part in it and are the check:

| with water | boils at, °C, measured | model | mole % water in the vapour, measured | model |
| --- | --- | --- | --- | --- |
| ethanol | 78.15 | 78.2 | 10.6 | 11.5 |
| 1-propanol | 87.72 | 88.2 | 56.8 | 58.7 |
| 2-propanol | 80.37 | 80.1 | 31.5 | 31.5 |
| tert-butanol | 79.91 | 78.6 | 35.4 | 42.8 |
| 1-butanol | 92.25 | 94.4 | 71 | 80.8 |
| 2-butanol | 88.5 | 90.3 | 66 | 67.9 |
| butanone | 73.45 | 75.1 | 33 | 36.6 |
| ethyl acetate | 70.4 | 71.1 | 24 | 32.4 |
| diethyl ether | 34.15 | 34.3 | 5 | 4.5 |
| benzene | 69.25 | 69.3 | 29.6 | 30.2 |
| toluene | 84.1 | 84.3 | 55.6 | 55.9 |

The temperatures are 0.8 K off on average and 2.2 K at worst; the vapour has up to 10 mole % too much water. For toluene the table prints 44.4 % water. That must be the toluene, because the vapour pressure of water at 84 °C alone makes 55 %.

Not covered: closed vessels, and acids, which have measured boiling curves of their own.

## Heats of solution in the databases against the formation heats (2026-12-24)

Every solid that has both was compared: the heat its database writes, and the one that follows from the NBS formation enthalpies of the solid and its ions. That gives 201 pairs over four databases. All but six solids agree within 20 kJ/mol, three quarters of the pairs within 4. The six are corrected in the databases the engine loads (`WATEQ4F_VALUES`, `MINTEQ_VALUES` in `lib.rs`), so that the heat of the step and the change of solubility with temperature follow the same number:

| solid | database | heat of solution written, kJ/mol | now |
| --- | --- | --- | --- |
| Ni(OH)2, in acid | WATEQ4F | +127.4 | −96.0 (`minteq.v4.dat`; NBS −97) |
| Cu2O, in acid | MINTEQ | −124.0 | +26.1 (`wateq4f.dat`; NBS +27) |
| MnCl2·4H2O | WATEQ4F | +72.7 | −11.0 |
| Mn3(PO4)2 | WATEQ4F, MINTEQ | +8.9 | −100.3 |
| Mg3(PO4)2 | MINTEQ | 0 (a placeholder) | −176.4 |
| PbF2 | MINTEQ | +20 | −3.0 |
| MgCO3 | MINTEQ | +20 | −25.8 (`wateq4f.dat`; NBS −48.6, `llnl.dat` −44.5) |

Until then only the heat of the step was replaced. In lye warmed by its own dissolving, from 25 to 33 °C, the wrong sign let ten times too much nickel hydroxide dissolve. Magnesium carbonate keeps a value 23 kJ/mol from the NBS solid's; the two databases describe less well-ordered solids, and the sign is what matters here.

Between 10 and 20 kJ/mol apart, and left as they were: the carbonate of iron, copper(II) chloride, tin(II) hydroxide and calcium sulfate. For iron carbonate it is the NBS value that is the odd one, so the distance alone does not say who is right there.

## Nickel in the default database (2026-12-24)

| constant | was, log K | now | source |
| --- | --- | --- | --- |
| Ni²⁺ + CO₃²⁻ = NiCO₃(aq) | 6.87 | 4.5718 | `minteq.v4.dat` (NIST 46); `sit.dat` has 4.20 |
| Ni²⁺ + 2 CO₃²⁻ | 10.11 | 6.2 | `sit.dat` (Baeyens and others 2003) |
| Ni(OH)₂ + 2 H⁺ = Ni²⁺ + 2 H₂O | 10.8, the aged crystal | 12.794, the fresh solid | `minteq.v4.dat` |

6.87 is the solubility product of the carbonate with its sign turned, so a mole of it per litre would have dissolved as the pair alone. All metal pairs that several of the shipped databases have were compared. Two more differ by over two powers of ten and were left as they are, because no lesson rests on them: FeHPO₄⁺ (17.78 in `wateq4f.dat`, 22.3 in `minteq.v4.dat`) and Cu(OH)₂(aq) (−13.68, −16.19).

A solid that the database in use does not list keeps the constant of a sister database if it falls apart into ions both know. That rule held for strong solutions only and now holds for all three databases.

## Heats of solution of 22 more salts (2026-12-24)

| salts | value | source |
| --- | --- | --- |
| dihydrogen phosphate of sodium, phosphate and hydrogen sulfate of potassium, both hexacyanoferrates of potassium, hydrogen phosphate and thiocyanate of ammonium; acetates of zinc, copper and lead, manganese(II) sulfate, magnesium chloride (6 H₂O), iron(III) chloride | formation enthalpy of the solid | NBS tables (Wagman and others 1982), single values |
| chrome alum, green chromium(III) chloride | formation of the solid less that in 800 mol of water; 41.1 and −0.2 kJ/mol | same |
| ammonium iron(II) and iron(III) sulfate, trisodium phosphate (12 H₂O) | 41, 69, 47 kJ/mol | International Critical Tables, vol. V (1929), pp. 191-206 |
| Rochelle salt | 51.64 kJ/mol | same, p. 150 |

Trisodium phosphate: the table's 61 kJ/mol includes 14 given off as part of the phosphate takes a proton from the water, which the engine works out by itself.

The registry's potassium ferrocyanide is the trihydrate. With the value of the dry salt 5 g of it would have warmed 100 mL of water by 23 °C; it cools it by 1.6. `no_salt_has_an_impossible_heat_of_solution` now bounds every salt.

Left out because sources disagree or none was found: sodium disulfite (8.6 against 22 kJ/mol), sodium hydrogen sulfite, dry calcium sulfite, chromium(III) nitrate, dipotassium hydrogen phosphate, ammonium carbonate, trisodium citrate, potassium hydrogen phthalate, maltose, acetanilide, paracetamol.

## Organic solids in water (2026-12-24)

| substance | constant | source |
| --- | --- | --- |
| benzoic acid | solubility, 0 to 100 °C | Seidell, 2nd ed. (1919), p. 133 |
| salicylic acid | the same, 0 to 80 °C, g/L turned into g/kg of water | same, p. 588, the averaged curve |
| phthalic acid | the same, 25 to 85 °C | International Critical Tables, vol. IV (1928), p. 252 |
| lactose monohydrate | the same, 0 to 89 °C, after a week | Seidell, p. 696 (Hudson 1908) |
| galactose | 68.3 g in 100 g of water at 20 to 25 °C | Seidell, p. 305 |
| sodium benzoate, potassium hydrogen phthalate | solubility, 0 to 100 and 25 to 35 °C | International Critical Tables, vol. IV, pp. 216-249 |
| protonation of benzoate, salicylate, phthalate, glycinate | log K and heats | `minteq.v4.dat` (NIST 46), unchanged |

From the three curves the crystals of the acids get a constant on `minteq.v4.dat`: the undissociated part of the saturated solution times the acid's own constant, fitted as A + C/T + D log₁₀ T. Benzoic acid lies within 5 % of each reading, salicylic within 6.5, phthalic within 0.3. The slope of the benzoic curve at 25 °C is a heat of solution of 24.0 kJ/mol; the calorimeter has 27.2.

Not used to make them, and met by them: benzoic acid in 1, 2, 3 and 4 g/L of sodium acetate at 25 °C dissolves to 4.65, 5.70, 6.70 and 7.60 g/L (Noyes and Chapin 1898, Philip 1905, in Seidell p. 134), and the engine is within 3 % of each. A 0.05 mol/kg solution of potassium hydrogen phthalate reads pH 3.99; the standard is 4.005. Common salt lowers the solubility of benzoic acid by a sixth at 0.5 mol/L; the engine gives a tenth (see the next but one section).

Any other molecular solid of the bulk shelf dissolves up to the one figure its row has, and where the row has a heat of solution too, that is the slope with temperature. How far this holds away from 20 °C was not checked.

## Vitamin C, aspirin and silica (2026-12-24)

| substance | constant | source |
| --- | --- | --- |
| ascorbic acid | pKa 4.2 and 11.6 | Wagner and Buettner 2023, a review |
| ascorbic acid | heat of solution 21.9 kJ/mol | slope of the solubilities of Shalmashi and Eliassi 2008, 20 to 50 °C (NIST ThermoML) |
| aspirin | pKa 3.49, log K of the crystal −5.20, heat 22.9 kJ/mol | Danil de Namor and others 2022, who quote the pKa and measured 3.76 |
| tartaric acid | solubility, 0 to 100 °C | Leidie, in Seidell, 2nd ed. (1919), p. 710 |
| silica gel | log K −2.71 with its slope | amorphous silica of `wateq4f.dat`, the same in the other two databases |
| silicic acid | formation enthalpy −1468.6 kJ/mol | NBS tables (Wagman and others 1982) |

Tenth-molar vitamin C reads pH 2.6. A saturated aspirin solution reads pH 2.6 too, and baking soda takes the tablet up with a fizz. For neither acid was a heat of ionisation found, so their constants do not move with temperature.

A silicate falls apart into its oxides, as a borate does: metasilicate gives one silicic acid and two hydroxides. Acid drops the silica as gel, which is written with two molecules of water and holds far more in the beaker. Quartz neither dissolves nor grows. Dissolved silica is counted as single molecules; commercial water glass (3.3 SiO₂ to one Na₂O) is mostly chains, so that bottle is not on the shelf.

## The activity equation of `minteq.v4.dat` (2026-12-24)

The constants of MINTEQA2 version 4 were brought to zero ionic strength with the Davies equation ([User Manual Supplement, EPA 1999](https://www.epa.gov/sites/default/files/documents/SUPPLE1.PDF), section 5.2), and the Davies equation is what the program uses with them. The PHREEQC translation gives 1152 species a line `-gamma 0 0`. In PHREEQC that line does not mean "no parameters": it [selects the WATEQ equation](https://water.usgs.gov/water-resources/software/PHREEQC/documentation/phreeqc3-html/phreeqc3-50.htm) with an ion size and a slope of zero, a limiting law that never turns round. At 2 mol/L the activity coefficient of an ion of charge 3 came out as 10⁻⁶ and that of its partner of charge 1 as 0.2, so highly charged complexes grew without bound; hydrochloric acid turned silver phosphate into a dissolved chloride complex instead of silver chloride. The lines are left out when the file is loaded, and PHREEQC then uses the Davies equation. The vendored file is not touched. Neutral molecules get the usual 0.1 I.

What this changed: silver phosphate and hydrochloric acid give silver chloride, salt lowers the solubility of the organic acids, and the constants fitted to measured solubilities on this file moved with it (`solubility-anchors-minteq.dat`).

| constant | value | source |
| --- | --- | --- |
| Na⁺ + PO₄³⁻ = NaPO₄²⁻ | log K 1.49 | `sit.dat` (97MAR/SMI, NIST critical constants) |
| K⁺ + PO₄³⁻ = KPO₄²⁻ | log K 1.30 | the same |
| hydrogen fluoride, dissolved | formation enthalpy −320.08 kJ/mol | NBS tables (Wagman and others 1982) |

`minteq.v4.dat` pairs sodium and potassium with hydrogen phosphate only, taken from the same constants, so lye could not take the last proton. A tenth-molar solution of trisodium phosphate now reads pH 12.15, where it was 12.31.

## Solids that acid takes up, and the cobalt route (2026-12-24)

A solid that is less soluble than what was put in dissolves up to its limit; if an acid then uses up what it gave, there is room for more. The chemistry and the solids are now gone through again until neither changes. Strontium hydroxide, sodium oxalate, silver sulfate and sodium fluoride dissolve whole in enough hydrochloric acid.

Strong cobalt chloride solutions are solved on `sit.dat`. Its phases stand in the first column of the file and were not read, so cobalt carbonate gave no gas and lye no hydroxide. They are read now, and a solid that only another database has is borrowed on the condition that holds everywhere else: it falls apart into ions both files have. `sit.dat` also lets electrons alone make chlorine and perchlorate out of chloride, iodate out of iodide and polysulfides out of sulfide, the last still counted as sulfide. The bench holds the oxidation state of a total and the other databases have only the reduced forms, so these 29 entries are left out on loading.

`pitzer.dat` has the interaction of ammonium with hydrogencarbonate but not the crystal; the crystal is set from the same solubilities as in the other two files.

## Cobalt and nickel in colour (2026-12-24)

Two papers of one laboratory (Yamamoto, Tabushi, Kitagawa and Shigematsu, [Bull. Inst. Chem. Res. Kyoto Univ. 38 (1960)](https://repository.kulib.kyoto-u.ac.jp/dspace/handle/2433/75766), 307 for nickel and 313 for cobalt) have the molar extinction coefficients in water and in mineral acids.

| | acid, mol/L | measured at 688 nm, L/(mol cm) | before | now |
| --- | --- | --- | --- | --- |
| cobalt(II) in hydrochloric acid | 2.4 | 0.3, no band | 23 | 0.02 |
| | 4.2 | 0.35, no band | 237 | 0.5 |
| | 6 | 4.3 | 576 | 6 |
| | 7.2 | 14 | 583 | 12 |
| | 12 | 160 | 600 | 180 |

`sit.dat` has the constant of CoCl₄²⁻ but no interaction coefficient with a cation. The constant (log K −5.2, was −2.09) and the coefficient with H⁺ (0.04) are fitted to the last three rows, taking 600 for the complex itself; the first two were not used beyond the check that the band is absent. The three lower chloro complexes are drawn pink, since no other band exists where they are most of the cobalt. A strong cobalt chloride solution used to read black; it is red now, and purple in 6 mol/L acid.

Nickel had no colour in water at all. Its bands are 394 nm (4.72), 650 nm (1.80) and 718 nm (2.06), the same in water, perchloric and sulfuric acid; the widths are read off figure 2. The ion pairs are drawn like the ion.

## Phenol, 2-naphthol, vanillin, paracetamol and aniline (2026-12-25)

These hardly dissolve in water, and dissolve whole in lye (aniline: in acid). Each is a conserved part on `minteq.v4.dat` with one constant for its proton, and a phase whose constant is the measured solubility times that.

| substance | pKa at 25 °C | heat of ionisation, kJ/mol | source of the constant | source of the heat |
| --- | --- | --- | --- | --- |
| phenol | 9.998 | 23.8 | Robinson, NBS 1967 | phenol and soda lye, both dissolved, 8.0 Cal/mol: Berthelot, Thermochimie II (1897), p. 485 |
| 2-naphthol | 9.51 | 19.0 | PubChem CID 8663 | the crystal in soda lye, 2.2 Cal/mol: Berthelot, p. 507, less the heat of solution |
| vanillin | 7.38 | 18.4 | Christensen and Hansen 1976 | dissolved, 9.3 Cal/mol: Berthelot, p. 525. The constant's move to 7.27 at 37 °C gives 16 |
| paracetamol | 9.5 | 23.8, taken from phenol | Kalantzi and others 2006 | none found; an assumption |
| anilinium | 4.601 | 32.4 | Harvey, Analytical Chemistry 2.1 | dissolved aniline and hydrochloric acid, 7.74 Cal/mol: Thomsen, Thermochemistry (1908), p. 121 |

Solubilities: Seidell, 2nd ed. (1919), and for paracetamol Granberg and Rasmuson 1999. The constants meet the readings within 9 % for phenol, 1 % for naphthol and 0.3 % for paracetamol. Vanillin has a single reading; away from 25 °C its solubility follows from the calorimetric heat of solution alone.

Not used to make them, and met by them: aniline between toluene and water at 25 °C (Riedel 1906, in Seidell p. 76). Beside 41.5, 20.7, 8.62 and 3.87 g in 100 cc of toluene the water holds 2.14, 1.50, 0.86 and 0.45 g; the engine has 2.30, 1.65, 0.93 and 0.48, all 6 to 10 % high. One number describes the pair, taken from the thinnest solution of the same series, so this checks the shape and not the level.

One limit. Phenol under water is really a liquid, already at 10 °C where Seidell's table starts, and holds 30 % of water at 30 °C (p. 480); above 68 °C the two mix in every proportion. The bench shows it as a solid up to 41 °C and as a pure liquid from there.

## Acids between water and an organic liquid (2026-12-25)

Only the uncharged molecule goes over, and carboxylic acids and phenols join in pairs there. With `a` for the molecule in the water, the organic liquid holds K a + P a² (mol/L). The aqueous engine gets both terms as further uncharged species, so ions, solid and organic layer are solved together, and salt, lye or acid in the water act on the split by themselves.

| acid | organic liquid | K at 25 °C | P at 25 °C, L/mol | heats, kJ/mol | readings |
| --- | --- | --- | --- | --- | --- |
| benzoic | benzene | 1.76 | 1230 | 10.9, −18.2 | Hendrixon 1897, 10 and 40 °C |
| benzoic | chloroform | 2.13 | 1530 | 4.6, −22.9 | the same |
| salicylic | benzene | 2.89 | 238 | 2.8, −18.8 | the same |
| salicylic | chloroform | 2.26 | 446 | 1.6, −26.3 | the same |
| phenol | benzene, 20 °C | 2.18 | 0.82 | | Philip and Bramley 1915 |
| phenol | toluene | 1.47 | 3.3 | | Herz and Fischer 1905, up to 0.53 mol/L in the water |
| phenol | chloroform | 1.40 | 23.8 | | Herz and Rathmann 1913, within 13 % |
| 2-naphthol | chloroform | 58 | | | Marden 1914 |
| vanillin | ether | 7.9 | | | Marden 1914 |
| phthalic | ether | 1.55 | | | Chandler 1908 |
| acetanilide | benzene, chloroform, ether | 1.65, 7.75, 2.98 | | | Farmer and Warth 1904, Marden 1914 |
| acetic | benzene | 0.014 | 0.0174 | | Herz and Fischer 1905, up to 6.7 mol/L in the water, within 10 % |
| formic | benzene | 0.024 | | | King and Narracott 1909 |
| propionic | ether, 18 °C | 1.97 | | | de Kolossovsky 1911 |

All are in Seidell, 2nd ed. (1919), pp. 4, 6, 137, 304, 447, 482, 483, 491, 570, 592 and 744. K and P are fitted to the readings after taking off what is ionised.

Not used for the fits:

| check | measured | engine |
| --- | --- | --- |
| benzoic acid, saturated in benzene, 25 °C, g/100 cc | 10.97 (Seidell 1910) | 10.93 |
| salicylic acid, saturated in benzene | 0.762 (von Euler and Löwenhamn 1916) | 0.95 |
| benzoic acid, saturated in chloroform | 18.0 and 22.0 | 13.5 |
| salicylic acid, saturated in chloroform | 2.17 (Herz and Rathmann 1913) | 1.25 |
| benzoic acid in water beside benzene at 20 °C, 0.0163, 0.0452, 0.0788, 0.150 g/100 cc (Nernst 1891) | | 0.0187, 0.0480, 0.0814, 0.1497 |

So benzene is right to some 25 %, and a strong solution in chloroform comes out two fifths low. The readings of Farmer (1903) at 25 °C lie a fifth below what Hendrixon and Nernst agree on. Phenol above half a mole per litre of water goes into toluene far more than two terms can say. A pair without a row is named as unknown, and all of the solute is then counted in the water.

## Freezing of solutions (2026-12-25)

Both tables are in International Critical Tables, vol. IV (1928), pp. 254-263, read from the page images. The values there are the lowering for each mol per kg of water; between two of them that number is interpolated and not the lowering.

**Lowest points** (`cryohydrate.rs`). 59 salts and molecules (71 since 2026-12-28, see the end of this file) have the strength and the temperature at which ice and crystals come out together. Below that no liquid is left. The six older rows are from Marion and others 2012 and from Seidell 1919. Urea's is the mixture sold for diesel exhausts, 32.5 % by weight, 12 °F. For sucrose, glucose, tartaric acid and the two hydrogen carbonates the printed course ends sooner; it is run on to where it meets the solubility, itself run on below 0 °C.

**Whole courses** (`freezing_curve.rs`). For substances whose activity no database here gives, the measured lowering stands in up to the strongest solution that was measured: five alcohols and ketones, hydrogen peroxide, six organic acids, glycine, urea, three sugars, ammonia, hydrochloric, sulfuric and nitric acid, soda and potash lye.

**Everything else** keeps the general model and its end at −21.1 °C, which is named when it is reached.

What the engine does with 50 mL of water, checked by tests:

| solution | begins to freeze, °C | from the table |
| --- | --- | --- |
| ethanol 15 g | −13.6 | 6.53 mol/kg |
| glycerol 15 g | −6.6 | 3.27 mol/kg |
| acetic acid 10 g | −5.6 | 3.34 mol/kg |
| sulfuric acid 10 g | −10.4 | 2.05 mol/kg |
| hydrogen chloride 5 g | −13.4 | 2.75 mol/kg |
| sodium hydroxide 5 g | −9.4 | 2.51 mol/kg |
| ammonia 5 g | −11.9 | 5.89 mol/kg |

These meet the tables they are made from, so they check the reading and not the values.

**Heat.** Ice and crystals form in the proportion that keeps the energy balance: the crystal gives back its heat of solution, with the heat capacities of both sides from the lowest point to 25 °C, and what a strong solution holds back goes off with it. 54 solutions, cooled by 8 to 30 kJ and warmed by as much, come back to the same mass, and to the same temperature within 0.02 °C, but for soda (0.20), potash (0.20) and potassium dichromate (0.04).

**Crystals that stand in for others.** Where the real crystal is not on the shelf, the nearest one is taken: dry sodium chloride, bromide and iodide for their dihydrates, six waters for nine in the nitrates of cobalt, nickel, copper (three) and magnesium, bischofite and epsomite for the crystals with twelve waters, dry glucose for its hydrate. The temperature and the strength of the solution are the measured ones; how much ice is left at the end, and the heat, are a little off.

**Not computed.** Crystals beside ice for acids, lyes and alcohols past the end of their courses; mixtures of two salts at their own common lowest point; iron(III) chloride, zinc chloride and sodium hydroxide as crystals from the cold, for want of a heat or of the hydrate.

## Calcium chloride past the equations (2026-12-25)

The solubility is Seidell's (p. 196). The heat of its solution ran to 25 waters for each mole; with 10 and 20 it now follows Thomsen (*Thermochemistry*, 1908, p. 87), joined at 100 waters to the NBS row. His reading at 200 waters, 3515 cal, does not fit his own neighbours or NBS and is not used; 2515 would.

Where a salt dissolves by the table because the equations have ended, the heat is booked if the crystal's heat of solution and the dilution of its ions were both measured. Beyond the strongest solution measured the last value stands, so 12 mol/kg of calcium chloride may be too warm by some kilojoules per mole. Where either is missing the temperature stays and that is said.

A pH that is outside the fitted range is not shown, and it now drives no acid out with the steam either: 132 g of calcium chloride in 100 g of water used to lose a tenth of its chloride as hydrogen chloride.

## Crystals that melt in their own water (2026-12-25)

The rule is in `crates/kerotakis-core/src/own_water.rs`. No heat of melting is stored for it. Eleven rows of heats of dilution are read from NBS Circular 500 (1952), on the page images. Where endless dilution is not printed for a salt it is the sum of its ions in the same work.

For seven crystals no heat was found for a solution as strong as their melt. There the heat of melting in the International Critical Tables, vol. V, p. 131, gives that one point, with the bench's own heats of formation and heat capacities for both sides, so that the crystal melts with the heat measured:

| Crystal | Measured, kJ/mol | Waters |
|---|---|---|
| Na2S2O3·5H2O | 49.65 | 5 |
| Na2HPO4·12H2O | 100.1 | 12 |
| CaCl2·6H2O | 37.3 | 6 |
| Ca(NO3)2·4H2O | 33.6 | 4 |
| Mg(NO3)2·6H2O | 41 | 6 |
| Ni(NO3)2·6H2O | 44.3 | 6 |
| Co(NO3)2·6H2O | 36.8 | 6 |

Zinc nitrate tests the rule, because nothing about its melting was used: it takes up 42.7 kJ/mol where 38.6 was measured in the same table, 11 % too much. Sodium acetate takes up 36.9; the table has no value for it.

Limits. The melting points are the registry's. For seven of the nine salts the solubility at that temperature is a little under the strength of the crystal; the lower hydrates that lie beside the melt there in truth are not on the shelf, except for calcium chloride. Dry salt lies there in their place, but only where the melt then holds more heat the warmer it is (sodium acetate, aluminium sulfate). For the others, among them thiosulfate, calcium and magnesium nitrate and barium hydroxide, it would dissolve with more warmth than the heating takes, so their melt holds all of the salt. (Corrected later the same day; before, it was dry salt for all, and the three points of thiosulfate, calcium chloride and magnesium nitrate were derived with it: -270.52, -205.11 and -206.56 kcal/mol, now -270.14, -204.88 and -206.20.) Disodium phosphate melts at 42 °C, where its curve reaches the strength of its crystal; 36 °C was measured. The heat capacity of a thiosulfate melt is that of its water alone.

## Six more salts with their heats of dilution (2026-12-25)

NBS Circular 500 (1952), read on the page images; kcal/mol, the first and last solution of each row and the end it is joined to:

| Salt | Page | Waters | Values | Endless dilution | From |
|---|---|---|---|---|---|
| CuCl2 | 208 | 10 to 400 | −55.48 to −60.94 | −61.175 | 5.00 kJ beyond 100 waters, the ions against that solution in the NBS tables of 1982, p. 2-154 |
| Mn(NO3)2 | 278–279 | 2.5 to 1000 | −142.58 to −151.65 | −151.88 | 0.23 further, as the nitrates of magnesium and calcium |
| NH4CH3COO | 143 | 5 to 400 | −146.97 to −148.10 | −148.28 | 0.18 further, as the acetates of sodium and potassium |
| Zn(CH3COO)2 | 187 | 50 to 800 | −264.30 to −267.90 | −269.44 | 6.44 kJ further, the ions against 800 waters in the NBS tables of 1982, p. 2-143 |
| (NH4)2SO4 | 69 | 20 to 300 | −280.47 to −280.135 | −280.38 | the ions of the same work |
| Pb(NO3)2 | 162 | 400 | −100.10 | −98.905 | 5.0 kJ further, the NBS tables of 1982, p. 2-120 |

The first four series do not meet the ions of the same work: they and the ions come from different measurements (copper chloride 3 kcal apart). Only differences within a series are used, so that does not matter; what has to be found is how much is left after the thinnest solution. Copper chloride had been left out for that reason; its solutions in 1000 and 2000 waters, which lie up to 0.9 kJ below the end taken here, still are.

Three more, among them the iron chlorides, because a reaction that goes from a pair without a row to one with a row is out of balance (iron(III) chloride etches copper):

| Salt | Page | Waters | Values | Endless dilution |
|---|---|---|---|---|
| FeCl2 | NBS 1982, 2-177 | 25 to 500 | −98.58 to −100.32 | −101.195, printed |
| NiSO4 | 248 | 200 to 50000 | −230.30 to −231.14 | −232.2, printed |
| FeCl3 | NBS 1982, 2-178 | 600 | −126.89 | −130.59: the ions, less the hydrolysis (3.8 kJ/mol) that the bench books by itself |

Dissolving iron(III) chloride gave 147 kJ/mol and gives 131.5; measured are 131.4 (NBS 1982, 600 waters) and 132.6 (Thomsen). Etching copper with it gave 17 kJ per mole of copper and gives 31; the measured solutions make 39 (iron(II) and copper chloride in 100 waters, NBS 1982).

**What did not work.** A pair without a row counts as holding no heat. Two stand-ins were tried on the rows there are, in kJ per equivalent at 1 equivalent per kg: the Debye–Hückel law misses by 2.4 and one share for each ion, each salt predicted from the others, by 2.1, where nothing at all misses by 2.5 to 2.6. Neither is used.

Ammonium sulfate with 10 waters and lead nitrate with 40 to 200 are Thomsen's (*Thermochemistry*, 1908, pp. 86–87).

**Check** with heats of solution that were not used, kJ/mol given off when the bench dissolves the crystal:

| Crystal | Waters | Before | Now | Measured |
|---|---|---|---|---|
| CuCl2 | 600 | 48.2 | 47.3 | 46.4, Thomsen; 49.8, NBS 1982 |
| CuCl2 | 25 | 48.2 | 35.3 | 35.6, NBS 1982 |
| CuCl2·2H2O | 400 | 19.3 | 18.4 | 17.6, Thomsen; 19.4, NBS 1982 |
| Zn(CH3COO)2·2H2O | 400 | 14.1 | 16.6 | 16.9, NBS 1982 |
| (NH4)2SO4 | 400 | −6.3 | −7.2 | −9.9, Thomsen; −7.2, Circular 500 |
| Pb(NO3)2 | 400 | −34.5 | −29.6 | −31.8, Thomsen; −30.6, NBS 1982 |

30 g of copper chloride in 100 mL of water used to reach 50 °C and now reaches 44 °C.

## Zinc ammines (2026-12-25)

The four constants are differences of formation Gibbs energies in the NBS tables of 1982 (pp. 2-138 and 2-141): log K 2.13, 4.37, 6.61 and 8.56. They replace those of llnl.dat (2.05, 4.26, 6.47 and 8.37). The heat of the fourth was already from the same tables. Ammonia still dissolves too little zinc hydroxide: 0.013 mol/L at 1.9 N, where 0.062 was measured; another preparation gave 0.089 at 1.3 N (Bonsdorff 1904, in Seidell 1919, p. 752).

## Cold brines (2026-12-25)

Mixtures of the chlorides and sulfates of sodium, potassium, calcium and magnesium below the freezing point of water follow the ColdChem model of Toner and Catling, distributed with PHREEQC (`data/thermo/coldchem.dat`, unchanged). No lowest point is stored. Computed and measured, °C:

| Salts | Computed | Measured |
|---|---|---|
| NaCl | −21.1 | −21.1 |
| KCl | −10.7 | −10.7 |
| MgCl2 | −33.2 | −33.5 |
| CaCl2 | −50.5 | −50.5 |
| NaCl + KCl | −23.1 | −22.9 |
| NaCl + MgCl2 | −35.3 | −35 |
| NaCl + CaCl2 | −51.4 | −52 |
| Dry salt to dihydrate | 0.17 | 0.1 |

Single salts keep their measured points in `cryohydrate.rs`. Four hydrates came to the shelf: NaCl·2H2O, MgCl2·8H2O, MgCl2·12H2O and MgSO4·11H2O. Their heats of formation are not measured ones: they are the NBS heats of the ions and water less the heat of dissolving that the model gives at 25 °C.

**Limits.** Double salts such as carnallite are not on the shelf, so single salts crystallise in their place. The pH of a cold mixture is not given.

## Four more crystals that melt in their own water (2026-12-25)

A melt is a solution as strong as its crystal. Its heat is the heat of melting less the heat of dissolving the crystal, so one measured heat of melting is enough.

| Crystal | Melts, °C | Heat of melting, J/g | Source | Other values |
|---|---|---|---|---|
| FeCl3·6H2O | 36.9 | 206 | [Hirschey 2021](https://www.osti.gov/servlets/purl/1813229), middle of 186 to 226 | 212 from Lemoine's heats of dilution, carried on by eye before the heat of melting was used |
| Fe(NO3)3·9H2O | 46.9 | 173 | the same, middle of 155 to 190.5 | |
| Ba(OH)2·8H2O | 77.9 | 301 | [Kanwischer and Tamme](https://ntrs.nasa.gov/citations/19850011200), who measured 304 | 266, [Xie 2017](https://www.mdpi.com/2076-3417/7/12/1317) |
| KAl(SO4)2·12H2O | 92.9 | 261 | [Molecules 24 (2019) 363](https://pmc.ncbi.nlm.nih.gov/articles/PMC6359154) | ammonium alum, 264 in the same work |

Lemoine's heats of diluting iron(III) chloride (Berthelot, *Thermochimie* II, p. 287) are 10.4, 3.0 and 2.0 kcal for two of iron, from 3 to 1, 1 to 0.5 and 0.5 to 0.25 mol of iron in a litre. The recognised text of that page has the first step wrong; the numbers are from the page image.

**Limits.** The heat of the alum stands with aluminium and sulfate, because potassium sulfate has no row. Aluminium sulfate with 18 waters takes its heat of melting from there and was not checked. Rochelle salt still does not melt: no heat of melting was found, and its tartrate is booked as an acid and a base.

## Melted hydrates with a second salt (2026-12-26)

The rule is in `crates/kerotakis-core/src/mixed_melt.rs`.

| What | Source | Value |
|---|---|---|
| Solubility of ten salts that the aqueous engine keeps otherwise (NaCl, KCl, NH4Cl, MgCl2, K2SO4, (NH4)2SO4, MgSO4, Na2SO4, Na2CO3, NaHCO3) | Smithsonian 1920, Table 165, pp. 169-170, from the page images | `beside` in `data/solutions/solubility-v1.toml` |
| MgCl2·6H2O melts | [International Critical Tables V](https://archive.org/details/international-critical-tables_1929_5), p. 131, from the page image | 116.7 °C, 172.5 J/g |

Two numbers of the model are chosen and not measured. The heat of melting stands for the curve down to 40 K below the melting point. How much ions and water hold on to each other is bounded at −12. The 40 K was set with the first three mixtures below in view; 15 K was taken first.

| Mixture | Measured, °C | With 15 K | With 40 K |
|---|---|---|---|
| Mg(NO3)2·6H2O + MgCl2·6H2O | 59 | 43.4 | 60.1 |
| CaCl2·6H2O + MgCl2·6H2O | 25 | 25.1 | 27.1 |
| Mg(NO3)2·6H2O + Al(NO3)3·9H2O | 61 to 66 | 33.4 | **38.6** |
| Na2SO4·10H2O + Na2HPO4·12H2O | 31.2 | 28.9 | 29.1 |
| Na2CO3·10H2O + Na2HPO4·12H2O | 27.3 | 28.4 | 28.4 |
| Zn(NO3)2·6H2O + NaNO3 | 32.7 | 35.9 | **35.9** |
| Ca(NO3)2·4H2O + Mg(NO3)2·6H2O | 30 | 40.4 | **41.1** |
| Zn(NO3)2·6H2O + KNO3 | 22.1 | 35.9 | **35.9** |

The model's number is the temperature at which the first of the mixture is liquid; bold is more than 3 K off. The last five were compared after the model stood. Measured values: [Applied Sciences 7 (2017) 1317](https://www.mdpi.com/2076-3417/7/12/1317), table 2, and [NASA TM-77778](https://ntrs.nasa.gov/citations/19850011200) for the third. Those with zinc nitrate are quoted from a search result for a paper of 2024 (PMC10964232) that could not be opened. The shares of calcium and magnesium nitrate in the table add to 80 %, so something may be missing there.

**Later the same day: two metals beside each other.** Nothing was chosen by the melting points. The Gibbs energy gets a term for each pair of cations: minus the difference of the stiffness that a mole of each brings, times the shares of the two. Equal salts then mix as if they were one. The other form that was looked at, the sum in place of the difference, fails for calcium with magnesium chloride (1.5 to 2.3 off in the logarithm against 0.03 to 0.24).

It was compared with solubilities of two salts in one water: [International Critical Tables IV](https://archive.org/details/international-critical-tables_1928_4), pp. 309, 310, 312 and 361 to 364, read on the page images, 127 mixtures. The number is how far the logarithm of the solid's product lies from its value for the salt alone, as a root mean square.

| Lies in the solution | Beside | Without the term | With it |
|---|---|---|---|
| NaNO3 | Mg(NO3)2, 25 °C | 1.55 | 0.22 |
| NaNO3 | Ca(NO3)2, 9 to 94.5 °C | 1.24 to 1.76 | 0.18 to 0.40 |
| KNO3 | Ca(NO3)2, 30 °C | 3.24 | **2.03** |
| NaCl | MgCl2, 0, 25 and 105 °C | 0.62, 0.62, 1.02 | 0.59, **0.78**, 0.33 |
| NaCl | CaCl2, 25 to 94.5 °C | 1.17 to 2.55 | 0.36 to 0.45 |
| KCl | MgCl2, 25 °C | 1.39 | 0.24 |
| KCl | CaCl2, 25 and 30 °C | 2.82, 3.05 | 0.96, 1.13 |
| hydrates of Mg and Ca | the alkali salts or each other | 0.02 to 0.40 | 0.02 to 0.34 |
| NaNO3 | Cu(NO3)2, 20 °C | 1.20 | **1.20** |
| Sr(NO3)2 or KNO3 | each other, 20 and 40 °C | 0.45 to 0.97 | the same |
| Ba(NO3)2 | NaNO3, 0 and 30 °C | 3.39, 1.66 | **the same** |
| all 127 | | 1.69 | 1.16 |

Sodium chloride in magnesium chloride at 25 °C and magnesium nitrate beside sodium nitrate (0.09 to 0.21) came out a little worse. The mixtures above melt at 34.1 (Zn and Na, measured 32.7), 33.9 (Ca and Mg, 30) and 35.4 °C (Zn and K, 22.1); the others stay as they were. The nitrate of aluminium takes no part, because its stiffness is not known. Whether the difference should count for a mole of ion or of charge these tables cannot tell, since in all of them where the stiffnesses differ one metal has a single charge. Counted by charge, calcium with magnesium nitrate would melt at 23 °C. Per ion was taken because the term follows so from water being replaced.

**Limits.** Mixtures of two nitrates are up to 25 K off. Double salts without a curve of their own do not form.

## Hydrates that dry by their heat alone (2026-12-26)

The rule is `dries_at_k` in `crates/kerotakis-core/src/phase_route.rs`. No new datum was taken in: the entropy of drying is the mean over the fifteen hydrates for which the registry holds both the enthalpy and the Gibbs energy of formation, 147.3 J/(mol K) for a mole of water, from 141.0 (magnesium nitrate) to 158.5 (copper chloride). Put in place of their own entropies it moves fourteen of the fifteen temperatures by 19 K or less, and that of copper chloride by 28 K.

| Hydrate | Dry at, by the rule |
|---|---|
| FeCl2·4H2O | 135 °C |
| Sr(OH)2·8H2O | 116 °C |
| K2CO3·1.5H2O | 159 °C |
| Na2S·9H2O | 129 °C |
| MnSO4·H2O | 198 °C |

**Limits.** These five were not compared with measured temperatures. All the water leaves in one step, as for the other hydrates here; lower hydrates between are not shown.

## Trisodium phosphate and ammonium alum (2026-12-26)

| Crystal | Melts on the bench, °C | Heat of melting, J/g | Source | Measured |
|---|---|---|---|---|
| Na3PO4·12H2O | 76.1 | 205, set | [NASA TM-77778](https://ntrs.nasa.gov/citations/19850011200), p. 35 and table 8 | 168, 191, 221 and 242 J/g; melts from 65 to 75 °C on |
| NH4Al(SO4)2·12H2O | 93.9 | 291, not set but worked out | [Molecules 24 (2019) 363](https://pmc.ncbi.nlm.nih.gov/articles/PMC6359154) | 264 J/g at 93.9 °C |

Trisodium phosphate: 205 is the middle of the measured range. The 242 J/g are for both steps of the melting, from 69 °C to about 80 °C, after which the hexahydrate is left. That one is not on the shelf, so all of the crystal melts at one temperature here.

Ammonium alum: solubility from Smithsonian 1920, Table 165, p. 169, from the page image; its last point is the crystal itself at its melting point. Heat of formation (−5942.37 kJ/mol) and heat capacity (683.2 J/(mol K)) from the NBS tables of 1982, p. 2-130, from the page image. 33.2 kJ/mol for dissolving follows from the same page (in 3500 waters) and the water. The density 1.64 g/mL is quoted from the CRC Handbook. The heat of its melt follows from the rows of aluminium and ammonium sulfate and comes out 10 % too high, mostly because the heat capacity of ammonium sulfate solutions is used beyond the strength it was measured at.

**Two rules corrected with them.** A salt of three ions beside other salts is weighed with the stiffness its single ions bring. Before, dry potassium alum with sodium nitrate fell apart at 25 °C and cooled itself to −25 °C. And a salt that gives out heat as it dissolves cannot dissolve better in warmer water: where its curve says so, the curve is that of a drier hydrate (cobalt nitrate, trisodium phosphate, aluminium sulfate).

**Limits.** The temperatures at which the alums begin to melt with other salts in them were not compared with measurements. Mixtures of an alum with chlorides or calcium salts are not worked out this way, because aluminium chloride and calcium sulfate have no curve here; they stay with the aqueous engine.

## Lithium chloride monohydrate (2026-12-26)

| Quantity | Value | Source |
|---|---|---|
| Heat of formation | -712.58 kJ/mol | [NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf), p. 2-292 |
| Gibbs energy of formation | -631.80 kJ/mol; dry salt -384.37 | the same, pp. 2-291 and 2-292 |
| Solubility, 0 to 160 °C | 15.3 to 34.2 mol/kg of water | [International Critical Tables IV](https://archive.org/details/international-critical-tables_1928_4), p. 233, from the page image |
| Transition to the dry salt | 98 °C | the same |
| Density | 1.78 g/mL | CRC Handbook, as quoted |

The new curve replaces the one of Seidell 1919, which ended at 100 °C. The tables name a crystal with two waters below 12.5 °C. It is not on the shelf, and its solubility stands for the monohydrate there.

**Limits.** The heats of lithium chloride solutions end at 3 waters for a salt, and a melt of the monohydrate at 98 °C has 1.8. So the melting of the crystal by itself is not worked out, and the bench says so.

## Salts that lose their water in steps (2026-12-26)

Heats and Gibbs energies of formation, kJ/mol, from the [NBS tables of 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf). Transitions and solubilities from the [International Critical Tables IV](https://archive.org/details/international-critical-tables_1928_4), read on the page images; those of zinc sulfate from [Seidell 1919](https://archive.org/details/2ndsolubilitieso00seiduoft), p. 754, whose curve the bench had already.

| Crystal | From, °C | Page | Heat | Gibbs energy | NBS page | Density, g/mL |
|---|---|---|---|---|---|---|
| SrCl2·2H2O | 61.34 | 231 | -1438.0 | -1281.8 | 2-277 | 2.67, [Wikipedia](https://en.wikipedia.org/wiki/Strontium_chloride) |
| MnCl2·2H2O | 58.09 | 224 | -1092.0 | -942.1 | 2-191 | 2.27, [Merck](https://www.merckmillipore.com/INTL/en/product/ManganeseII-chloride-dihydrate,MDA_CHEM-105934) |
| CoCl2·2H2O | 56, in brackets there | 225 | -923.0 | -764.7 | 2-170 | 2.477, [WebElements](https://winter.group.shef.ac.uk/webelements/compounds/cobalt/cobalt_dichloride_dihydrate.html) |
| FeCl2·2H2O | 65 | 224 | -953.1 | none | 2-177 | 2.35, [rokuhnite](https://webmineral.com/data/Rokuhnite.shtml) |
| FeSO4·4H2O | 56.6 | 225 | -2129.2 | none | 2-179 | 2.29, [rozenite](https://webmineral.com/data/Rozenite.shtml) |
| FeSO4·H2O | 64 | 225 | -1243.69 | none | 2-179 | 3.05, [szomolnokite](https://webmineral.com/data/Szomolnokite.shtml) |
| CoSO4·6H2O | 40.7 | 225 | -2683.6 | -2235.36 | 2-171 | 1.97, [moorhouseite](https://webmineral.com/data/Moorhouseite.shtml) |
| ZnSO4·6H2O | 39 | Seidell 754 | -2777.46 | -2324.44 | 2-140 | 2.03, [bianchite](https://webmineral.com/data/Bianchite.shtml) |
| ZnSO4·H2O | 70 | Seidell 754 | -1304.49 | -1131.99 | 2-140 | 3.195, [gunningite](https://webmineral.com/data/Gunningite.shtml) |
| MnSO4·5H2O | below 27 | 224 | -2553.1 | none | 2-192 | 2.03, [jokokuite](https://webmineral.com/data/Jokokuite.shtml) |

The densities are quoted, not measured values of a named paper. The heat of a transition is not a datum of its own: it follows from the heats of formation. The tables also give 60.3 °C for the step of iron(II) sulfate from seven waters straight to one. It is metastable and was not used.

With the six new crystals whose Gibbs energies are known, the entropy that crystal water gains is still 147 J/(mol K) in the mean. Crystals of more than two waters stay within 20 K of the temperature it gives; those of one or two scatter up to 46 K (zinc sulfate, one water).

**Limits.** Nickel chloride goes without its step. Between two forms the vessel rests over half a kelvin, not at one temperature. A dry crystal without liquid water still loses all of it at once.

## Epsom salt and nickel sulfate (2026-12-26)

The same sources: International Critical Tables IV, p. 228 (magnesium sulfate) and p. 226 (nickel sulfate), read on the page images, and the NBS tables of 1982. Densities as printed by Webmineral.

| Crystal | From, °C | Heat, kJ/mol | Gibbs energy, kJ/mol | Heat capacity, J/(mol K) | NBS page | Density, g/mL |
|---|---|---|---|---|---|---|
| MgSO4·6H2O | 48.2 | -3087.0 | -2631.8 | 348.11 | 2-263 | 1.76, [hexahydrite](https://webmineral.com/data/Hexahydrite.shtml) |
| MgSO4·H2O | 68 | -1602.1 | -1428.7 | none | 2-263 | 2.57, [kieserite](https://webmineral.com/data/Kieserite.shtml) |
| NiSO4·7H2O | below 31.5 | -2976.33 | -2461.83 | 364.59 | 2-167 | 2, printed without decimals, [morenosite](https://webmineral.com/data/Morenosite.shtml) |

Gibbs energies of Epsom salt (-2871.5, p. 2-263) and dry magnesium sulfate (-1170.6, p. 2-262) came in with them.

The curve of magnesium sulfate replaces that of the Smithsonian Tables, which stood by for melts only, and the ion model for how much dissolves. Hot, the two disagree with one another: at 100 °C the Smithsonian Tables have 6.1 mol/kg and the critical tables 5.9.

**Limits.** The two crystals of nickel sulfate with six waters, blue to 53.6 °C and green above, are one here. The solubility of kieserite is given without an accuracy in the source.

## Dry crystals that lose their water in steps (2026-12-27)

The rule is `drying_steps` in `crates/kerotakis-core/src/phase_route.rs`: a crystal becomes, of the drier ones on the shelf, the one over which its steam reaches one atmosphere at the lowest temperature. That temperature follows from the heats and Gibbs energies of formation at 25 °C, with a constant heat of drying. Where only the heat is known, the mean entropy of crystal water (147 J/(mol K)) stands in for the Gibbs energy. A tabulated temperature of dehydration holds for the last water.

| Crystal | Steps, waters left at °C |
|---|---|
| CuSO4·5H2O | 3 at 101, 1 at 107, dry at 200 (tabulated) |
| MgSO4·7H2O | 6 at 93, 1 at 108, dry at 265 (tabulated) |
| FeSO4·7H2O | 4 at 89, 1 at 89, dry at 226 |
| ZnSO4·7H2O | 6 at 84, 1 at 94, dry at 223 |
| MnSO4·5H2O | 1 at 82, dry at 198 |
| CoSO4·7H2O | 6 at 88, dry at 118 |
| NiSO4·7H2O | 6 at 85, dry at 130 |
| MnCl2·4H2O | 2 at 108, dry at 185 |
| CoCl2·6H2O | 2 at 102, dry at 151 |
| SrCl2·6H2O | 2 at 102, dry at 184 |
| FeCl2·4H2O | 2 at 109, dry at 160 |
| NiCl2·6H2O | 4 at 102, 2 at 109, dry at 141 |

**Against measurements.** Vapour pressures over pairs of crystals, from the [International Critical Tables VII](https://archive.org/details/international-critical-tables_1930_7) (1930), read on the page images. The last column is the temperature the rule gives for that pressure, less the measured one.

| Pair | Page | K and atm | Rule less measured, K |
|---|---|---|---|
| CuSO4, 5 and 3 waters | 263 | 298.1, 0.0103; 373.1, 0.931 | -0.1; -0.6 |
| CuSO4, 3 and 1 | 263 | 298.1, 0.00686; 373.1, 0.721 | +0.1; +0.1 |
| MgSO4, 7 and 6 | 292 | 288.05, 0.00641; 318.17, 0.0753 | +3.3; +5.5 |
| ZnSO4, 7 and 6 | 254 | 289.6, 0.0096; 307.6, 0.0375 | -0.6; -1.5 |
| ZnSO4, 6 and 1 | 254 | 290.95, 0.0104; 304.8, 0.02773 | -0.5; -0.7 |
| MnSO4, 5 and 1 | 276 | 282.1, 0.00741; 293.1, 0.01703 | -3.9; -4.2 |
| CoCl2, 6 and 2 | 280 | 296.15, 0.0084; 325.35, 0.0639 | +0.4; +0.2 |
| CoSO4, 7 and 6 | 281 | 298.1, 0.0224; 313.32, 0.0637 | +0.4; +0.1 |
| SrCl2, 6 and 2 | 298 | 287.85, 0.00432; 323.1, 0.06126 | -1.7; +0.4 |
| NiCl2, 6 and 4 | 283 | 303.8, 0.0200; 308.35, 0.0296 | -0.5; +0.9 |
| NiCl2, 4 and 2 | 283 | 298.1, 0.0080; 339.44, 0.1106 | +1.2; -0.2 |

Copper sulfate is given there by formulas and worked out at the ends of their range. Points above the temperature at which the wetter crystal gives way in its solution were left out: for zinc sulfate they run from -7 to -14 K, and for manganese sulfate the pressure printed at 60 °C is higher than that of pure water. Strontium chloride at 0 °C (0.0005 atm) is 11.5 K off, and off the run of its own table. The heats and Gibbs energies of the NBS tables may rest in part on the same measurements, so this is a check of the rule more than of the numbers.

**Not matched.** Over crystals of one or two waters the old pressures and the heats of formation disagree: MgSO4·H2O and ZnSO4·H2O 63 and 72 K at 25 °C, MnSO4·H2O 64 to 66 K, FeSO4·H2O 80 to 93 K, SrCl2·2H2O 41 to 53 K. The old pressures are all too high for the heats. CuSO4·H2O dries at 196 °C by the formula there; the 200 °C tabulated here stays.

**Nickel chloride.** Heats of formation from the NBS tables, p. 2-166: -1516.7 kJ/mol with four waters, -922.2 with two; Gibbs energy with four waters -1234.9. The Gibbs energy printed with two waters, -760.1, was not used. Five pressures over the pair of four and two waters give -753.1 to -753.8, and the pressure over the crystal with two waters at 100 °C (0.164 atm, p. 283) gives -751.9 without the crystal of four. The value here is -753.4, fitted to the first five, so the last line of the table above is no check. The step from six waters to four, 35.2 °C, is the transition point on p. 283; volume IV, p. 225, has the break of the curve at 72 °C and leaves the drier crystal open. Densities: 2.24 g/mL from the unit cell with four waters ([SpringerMaterials](https://materials.springer.com/isp/crystallographic/docs/sd_1003829)), 2.60 worked out here from the cell with two ([abstract](https://www.researchgate.net/publication/399066888_Preparation_Features_and_Some_Properties_of_Nickel_Chloride_Crystal_Hydrates)).

Copper sulfate:

| Quantity | CuSO4·3H2O | CuSO4·H2O | Source |
|---|---|---|---|
| Heat of formation, kJ/mol | -1684.31 | -1085.83 | [NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf), copper, from the page image |
| Gibbs energy of formation, kJ/mol | -1399.96 | -918.11 | the same; five waters -1879.745, dry -661.8 |
| Heat capacity, J/(mol K) | 205 | 134 | the same |
| Density, g/mL | 2.663 | 3.30 | [Handbook of Mineralogy](https://www.handbookofmineralogy.org/pdfs/bonattite.pdf), bonattite; [Mindat](https://www.mindat.org/min-3249.html), poitevinite |

Its solubility now comes from the [International Critical Tables IV](https://archive.org/details/international-critical-tables_1928_4), p. 222, read on the page image, from -1.6 to 130 °C, with the crystal of three waters from 101 °C. The tables put a question mark behind that crystal. The curve replaces that of the Smithsonian Tables, which ended at 100 °C; at 30 °C it holds 4 % less.

**Limits.** What was measured are pressures below one atmosphere, not the steps themselves. Iron(II) sulfate goes through four waters to one within half a degree, closer than the rule can tell. The crystals of cobalt and nickel sulfate with one water came later the same day, see below. The mineral poitevinite holds iron in place of some copper, so its density stands in for that of the pure salt.

## Cobalt and nickel sulfate with one water (2026-12-27)

From C. W. DeKock, *Thermodynamic Properties of Selected Transition Metal Sulfates and Their Hydrates*, [U.S. Bureau of Mines Information Circular 8910](https://archive.org/details/thermodynamicpro00deko) (1982), read on the page images. A work of the U.S. government; the Library of Congress knows of no restriction.

| Crystal | Heat of formation, kcal/mol | kJ/mol | Gibbs energy used, kJ/mol | Table | Density, g/mL |
|---|---|---|---|---|---|
| CoSO4·H2O | -286.800 | -1199.97 | none | 29 | 3.28, [cobaltkieserite](https://www.mindat.org/min-26414.html), calculated |
| NiSO4·H2O | -284.600 | -1190.77 | none | 34 | 3.34, [dwornikite](https://www.mindat.org/min-1336.html), calculated |
| NiSO4·4H2O | -499.400 | -2089.49 | -1746.87 | 35 | 2.34, estimated: molar volume on the line between one and six waters |

The Gibbs energy with four waters rests on steam measured over it and the crystal with six between 313 and 326 K. Its heat was worked out there with an estimated entropy. The NBS tables print -2104.1 kJ/mol; the circular shows that this would leave no crystal with six waters at 25 °C. Two values were not used. The Gibbs energy printed for CoSO4·H2O, -239.762 kcal/mol, does not follow from the heat and entropy beside it and would have the crystal dry at -5 °C. The entropy of NiSO4·H2O is an estimate.

Steps now: CoSO4·7H2O to 6 waters at 88 °C, 1 at 100, dry at 201. NiSO4·7H2O to 6 at 85, 4 at 94, 1 at 119, dry at 243.

One more measured pressure: NiSO4 with 7 and 6 waters, 0.02722 atm at 298.1 K (International Critical Tables VII, p. 285). The rule is 1.6 K below.

**The last water.** The circular's own heats and Gibbs energies, taken with the same formula:

| Crystal with one water | Bench, °C | Circular, °C |
|---|---|---|
| MnSO4 | 198 | 177 |
| FeSO4 | 226 | 190 |
| NiSO4 | 243 | 221 |
| ZnSO4 | 223 | 242 |

So the last step is known to some 20 to 40 K, and the bench is to be read that way. The old pressures speak less against it than it seemed. Those the Critical Tables print over CoSO4·H2O and NiSO4·H2O (reference 848, pp. 281 and 284) are 0.228 and 0.211 atm at 60 °C, and over pure water it is 0.197. No crystal that is stable beside its steam can give more than water does. The pressures over FeSO4·H2O come from the same reference.

**Limits.** The measured entropy of dry nickel sulfate, 24.21 cal/(mol K) = 101.3 J/(mol K) in the circular, would replace the 92 behind the Gibbs energy of the NBS tables (-759.7) and lower the last step of nickel sulfate. With it the mean entropy of crystal water no longer stays within the 1 J/(mol K) that a test allows around the constant in use, so it waits. Cobalt sulfate gives its crystal with one water from its strong solution at 64 °C; the Critical Tables carry the curve of the crystal with six on to 100 °C, and no curve for the other was found.

### Strontium chloride follow-up (2026-12-27)

The two-step result above predates the monohydrate. With its [NBS formation
energies](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf) (−1136.8 and −1036.3
kJ/mol for ΔH and ΔG), the one-atmosphere calculation gives 6 → 2 at 102 °C,
2 → 1 at 144 °C and 1 → 0 at 226 °C. These are calculated temperatures.

The last step implies 132.3 J/(mol K). Withholding the monohydrate Gibbs
energy gives a −51 K error with the general mean of 147.3 J/(mol K).
The average for the two waters of this salt, 137.4 J/(mol K), gives −18 K.
This fallback was chosen after seeing the discrepancy. It is not independent
validation. [Blijlevens et al., Table 2](https://publications.tno.nl/publication/34639730/ppXAoC/blijlevens-2022-study.pdf#page=6)
report 116 ± 27 J/(mol K) from pressures for the last water at a one-bar
reference. That uncertainty still leaves the last transition poorly constrained.

## Liquids in much water (`data/solutions/thin-solutions-v1.toml`, 2026-12-27)

| rows | source | how it was compared |
|---|---|---|
| Henry's constants of five alcohols | Sander 2023, rows of Butler et al. 1935 | the reviews in the same table, mol/(kg bar): methanol 170 to 220 beside 230, ethanol 170 to 200 beside 190, 1-propanol 130 to 150 beside 140, isopropanol 120 to 130 beside 120, tert-butanol 69 to 79 beside 83 |
| Henry's constant of acetone | Sander 2023, reviews of 2011 to 2019 | three of those four have 270, one 290; most measured rows lie between 240 and 350 |
| heats of solution of methanol, ethanol, 1-propanol | International Critical Tables V, pp. 159-160 (Bose) | the straight line through 10 and 5 mol% taken to zero; Table 1 on p. 148 has 8.37, 10.63 (13 °C) and 12.76 kJ/mol beside 7.69, 11.84 and 11.85 |
| heats of solution of isopropanol, tert-butanol, acetone | the same, Table 1, pp. 148-149 | not compared with a second source |
| heat capacities in much water | Plyasunov and Shock 2001; Shock and Helgeson 1990 | read in the WORM database, not in the papers |

| what isooctane takes up out of the gas, five alcohols | Stephens et al. 2011, Table 1 | with Henry's constants above against log P by shaking, Table 2 there: ethanol -1.88 beside -2.00, 1-propanol -1.34 beside -1.42. Methanol, isopropanol and tert-butanol have no second value |

Acetone has no value in isooctane. By its vapour log P is -1.04, by shaking -0.80; the group model with the measured water gives -0.88.

No heat capacity in water was found for isopropanol and tert-butanol. They have that of 1-propanol and 1-butanol, an estimate. The table does not say that its tert-butanol was crystalline at 15 °C; the melting point does.

The exponent 8 of the rule is fitted to nine vapours over spirit (Smith 1975). Not fitted are the partial pressures on pp. 290-291 of International Critical Tables III. The mole fraction in the vapour is off by, root mean square:

| liquid | °C | group model alone | now |
|---|---|---|---|
| methanol | 40, 59 | 0.032 | 0.026 |
| ethanol | 20 to 75 | 0.019 | 0.016 |
| 1-propanol | 30 to 80 | 0.025 | 0.025 |
| acetone | 25 to 60 | 0.046 | 0.033 |

## Vapour pressures of pure liquids (`data/solutions/vapour-pressure-v1.toml`, 2026-12-27)

Read off the page images of International Critical Tables III, pp. 216-219. Two values that lie off the curve through their neighbours were left out: 1-propanol at 105 °C (1097 mm) and 1-butanol at 70 °C (112.3 mm). Four of the liquids were compared with the pure ends of the mixtures on pp. 290-291, and ethanol with Smith 1975: all twelve values within 4 %. The registry's boiling point is kept, and the points within 5 K of it give way to it.

**23 more, the same day** (pp. 201 and 215-225): bromine, five hydrocarbons and benzene and toluene, three halogenated ones, five esters, three acids, acetic anhydride, butanone, aniline and benzaldehyde. Left out because they lie 5 % and more off the curve through their neighbours or to the boiling point: butanone at 50 °C (300 mm), aniline at 50 °C (2.4 mm), benzaldehyde at 30, 40 and 80 °C. The row for amyl alcohol (p. 220) is not used: 731 mm at 130 °C does not go with the 137.75 °C printed as its boiling point.

They were compared with data sheets of 1999 (USCG CHRIS, section 9.25), over all temperatures that both cover:

| within | liquids |
| --- | --- |
| 1 to 3 % | benzene, heptane, pentane, propyl acetate, propanoic acid, toluene, cyclohexane, hexane, bromine, formic acid, chloroform above -20 °C |
| 5 to 8 % | dichloromethane, methyl acetate, ethyl formate, acetic anhydride, octane (between 77 and 99 °C), butanone (at 20 °C) |
| more | benzaldehyde 11 %, aniline 20 % below 75 °C, butanoic acid 30 % at 21 °C and 9 % at 49 °C |

Which of the two is right for the last three is not settled; the tables of 1928 rest on measurements they name.

**One line for the liquids with a data sheet.** The heat of vaporisation falls as a liquid warms. With a fall of 50 J/(mol K) a line from the sheet's lowest pressure to the boiling point was compared with the whole curve, for each liquid that has both (root mean square, straight line first): toluene 8.6 and 1.3 %, 1-propanol 8.2 and 1.4, 1-butanol 10.9 and 5.9, glycol 6.9 and 2.4, ethanol 4.6 and 1.9, acetic acid 3.7 and 1.5, ether 3.8 and 2.6, hexane 4.2 and 2.9, ethyl acetate 3.3 and 1.1, bromine 3.1 and 0.8, formic acid 2.2 and 1.7, cyclohexane 2.0 and 1.3. Two got worse, methanol (0.7 and 3.6) and acetone (2.9 and 3.5); both have a curve of their own.

**The rule for the rest** (dodecane, hexadecane, cyclohexene, pentyl and isoamyl acetate and the like): at the boiling point T, 91.4 + 20 ln(T/350 K) J/(mol K), and the same fall. Fitted to 23 curves of liquids without hydroxyl groups; each judged at 20 and 30 °C by a fit without it: 6 % off in the mean, 16 at most. Trouton's rule: 16 and 60.

**Against mixtures.** The eleven mixtures with water of Lecat (above) had no part in this. They came from 1.1 to 0.8 K off in the mean, from 2.6 to 2.2 at worst. Water itself, from its boiling point and heat alone, has 3.18 kPa at 25 °C; 3.17 is measured.

## Barium hydroxide with one and three waters (2026-12-27)

Heats of formation from the [NBS tables](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf), table 96: -1849.3 kJ/mol with three waters, -1248.5 with one. Densities 2.89 and 3.68 g/mL are estimates: molar volumes on the line between the dry base and the crystal with eight waters. The [International Critical Tables IV](https://archive.org/details/international-critical-tables_1928_4), p. 232, put the change from eight waters at 78.0 °C and write "4(?)" for the crystal that follows. The NBS tables have none with four, so the bench takes the one with three. No solubility is given at 78.0 °C either: the 841 g/kg in the table lies on the curve between the readings at 75 and 80 °C. No pressures were found: they dry at 125 and 148 °C by their heats and the mean entropy of crystal water, and that can be 40 K off.

## Calcium chloride with one, two and four waters (2026-12-27)

The bench had the crystal with six waters only. Above 30 °C the dry salt came out of a strong solution in place of the crystals that do, and took up heat where they give it off.

| Crystal | Heat of formation, kJ/mol | Gibbs energy of the step to the next, kJ/mol | Density, g/mL |
|---|---|---|---|
| CaCl2·6H2O | -2607.9 | 24.81 | as before |
| CaCl2·4H2O | -2009.6 | 26.80 | 1.826, [ghiaraite](https://www.handbookofmineralogy.org/pdfs/ghiaraite.pdf), measured on the synthetic salt |
| CaCl2·2H2O | -1402.9 | 17.12 | 1.838, from the [unit cell](https://www.crystallography.net/cod/1001835.html) of Leclaire and Borel (1977) |
| CaCl2·H2O | -1109.2 | none, by the mean entropy | 1.96, estimated: molar volume halfway between the dry salt and the crystal with two |
| CaCl2 | -795.8 | | as before |

The heats are from the [NBS tables](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf), pp. 2-267 and 2-268. The Handbook of Mineralogy also has the crystal with two waters, sinjarite, at 1.66 g/mL. That is from an impure mineral without a refined cell and was not used.

**Solubility.** [Seidell 1919](https://archive.org/details/2ndsolubilitieso00seiduoft), p. 196 (Roozeboom), goes on to 260 °C. The readings above 100 °C were left out until now: 173, 191, 222.5, 255 and 297 g in 100 g of water at 120, 140, 160, 170 and 175.5 °C with two waters; 300, 311, 332 and 347 at 180, 200, 235 and 260 °C with one. The crystals change at 29.8, 45.3 and 175.5 °C.

**Drying.** Steam over the crystals was measured ([International Critical Tables VII](https://archive.org/details/international-critical-tables_1930_7), p. 294): six and four waters 0.00668 atm at 298.1 K, four and two 0.00447 atm at 298.1 K, two and one 0.230 atm at 402.1 K to 1.108 atm at 448.6 K. With the heats above they give the steps of the table. The crystal with two waters then dries at 172 °C.

**Limits.** The steps are taken from these pressures, so the pressures do not test them. The pressures rise with temperature as if the outer waters took 47 to 48 kJ/mol, and the tables say 57 to 62. Both cannot hold; within the range where these crystals exist it moves the temperature by some 9 K. For the last water there are three pressures, 0.00009 to 0.00176 atm from 273 to 323 K, over a "lowest hydrate" that is not named. They rise as if it took 44 kJ/mol where the tables give 72, and were not used. Its temperature, 213 °C, rests on the mean entropy and can be 40 K off.

## Vapour over cool salt solutions (`cool_vapour` in `data/solutions/electrolyte-solutions-v1.toml`, 2026-12-28)

Read off the page images of International Critical Tables III (1928), pp. 294-299: per cent of the water's vapour pressure taken away by a mole of salt in a kilogram of water, 15 salts, at 22 to 40 °C. Ammonium nitrate at 40 °C was left out: its two values do not fit those at 60 to 100 °C on the same page.

Checked with humidities over saturated solutions at 25 °C (Greenspan, J. Res. Natl. Bur. Stand. 81A (1977) 89, table 2), which are in no table of the bench:

| salt | NBS | boiling points as they are | with the heat of dilution | with cool measurements too |
| --- | --- | --- | --- | --- |
| potassium hydroxide | 8.2 | 17.2 | 10.5 | 9.2 |
| lithium bromide | 6.4 | 18.0 | 8.7 | 8.0 |
| lithium chloride | 11.3 | 25.9 | 15.2 | 15.0 |
| magnesium chloride | 32.8 | 45.1 | 38.3 | 40.0 |
| sodium iodide | 38.2 | 44.0 | 44.8 | none |
| potassium carbonate | 43.2 | 56.9 | 56.9 (heat known for thin solutions only) | 45.0 |
| magnesium nitrate | 52.9 | 63.8 | 58.9 | none |
| cobalt chloride | 64.9 | 74.5 | 74.5 (no heat) | none |
| potassium iodide | 68.9 | 68.0 | 71.1 | 70.0 |
| strontium chloride | 70.9 | 78.5 | 78.5 (thin solutions only) | 76.4 |
| sodium nitrate | 74.3 | 72.9 | 76.3 | none |
| sodium chloride | 75.3 | 77.0 | 77.4 | 75.6 |
| ammonium chloride | 78.6 | 78.8 | 78.7 | none |
| ammonium sulfate | 81.0 | 83.1 | 83.8 | none |
| potassium chloride | 84.3 | 84.3 | 84.4 | none |
| potassium nitrate | 93.6 | 91.9 | 91.9 | none |

Magnesium chloride was measured in the cold up to 3.7 mol/kg only and is saturated at 5.8; there the two sources pull apart, and the value further from NBS was kept because the rule is one for all.

## The last water of calcium chloride (2026-12-28)

The earlier 1.96 g/mL estimate for CaCl₂·H₂O above used an interpolated molar
volume. [Eberbach et al., figure 5c](https://pmc.ncbi.nlm.nih.gov/articles/PMC12333002/#fig5)
show two formula units in the Pmmn cell (deposition 2354016).
[Table S2, p. 6](https://doi.org/10.1021/acs.cgd.4c00628.s001) gives a volume
of 0.185 nm³. Dividing the mass of two formula units, 2 × 128.99 g/mol
divided by Avogadro’s constant, by 1.85 × 10⁻²² mL gives **2.32 g/mL**.
The registry keeps the estimated tier because this is a derived crystal density.

In the same study the 12 mbar heating ramp at 0.1 K/min reached the
dihydrate-to-monohydrate transition at 81 °C and the last loss at 110 °C.
The dashboard compares both with the calculated equilibrium temperatures
at that water vapour pressure. The ramp includes kinetic delay. It provides
no direct fit for the missing final Gibbs energy. During cooling the salt
visited a hydrate with one water per three formula units. That phase remains
outside the bench model. The pressure here is a diagnostic input, separate
from the bench's ordinary heating conditions.

## Dry copper(II) hydroxide (2026-12-28)

[Endoh, Doi and Kato (1973), process (a)](https://doi.org/10.1246/nikkashi.1973.2283)
report 157 °C and 11.4 kcal/mol for dehydration at one atmosphere.
The dry decomposition table uses that temperature as a single threshold
and charges 47.6976 kJ per mole of CuO and steam formed. The bench can
convert only part of the powder if the available heat runs out. The
aqueous route continues to handle a suspended precipitate. Particle size,
heating rate and the subsequent crystallisation of CuO remain outside this
comparison. The original d16 script and the 4 kJ follow-up retain their
first observations and outcome thresholds.

## Nickel and cobalt nitrate with three waters (2026-12-28)

| Crystal | Heat of formation, kJ/mol | Density, g/mL |
|---|---|---|
| Ni(NO3)2·3H2O | -1326.3 | 2.34, estimated |
| Co(NO3)2·3H2O | -1325.9 | 2.25, estimated |
| Ni(NO3)2 | -415.1 | 3.11, from the [unit cell](https://www.crystallography.net/cod/1542186.html) of Weigel, Imelik and Laffitte (1962) |
| Zn(NO3)2 | -483.7 | 3.15, estimated: molar volume halfway between the nitrates of nickel and cobalt |

The heats are from the [NBS tables](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf). No density of the crystals with three waters was found. Their molar volumes lie on the line between the unit cells with two and with six waters.

**Solubility.** [International Critical Tables IV](https://archive.org/details/international-critical-tables_1928_4), p. 225. The cobalt curve replaces the older one of Seidell 1919 and goes to 91 °C, where the crystal with three waters melts. The crystals change at 54.5 °C (nickel) and 55 °C (cobalt).

**Heat of melting.** The 36.8 kJ/mol of the crystal with six waters of cobalt nitrate stay as measured. The heat of its melt is worked out from them, and with the change at 55 °C it moves from -111.45 to -111.35 kcal/mol.

**Barium hydroxide at 78 °C.** 90 g of the dry base in 100 mL of water, heated with 60 kJ and cooled with 30, used to rest at 78 °C with 990 g dissolved in a kilogram of water. The table has 841. Now 0.197 mol lie there with eight waters and 0.103 mol with three. By hand: 0.197 x 95 + 0.103 x 31 = 21.9 kJ, and 21.6 are left after cooling the solution to 78 °C.

## Nitrates to oxides (2026-12-28)

From [Stern 1972](https://srd.nist.gov/jpcrdreprint/1.3253104.pdf), the review that the bench already used for the alkali nitrates.

| Nitrate | Falls apart at, K | Heat, kJ/mol | Leaves |
|---|---|---|---|
| magnesium | 600 | 255.14 | MgO |
| calcium | 833 | 369.49 | CaO |
| strontium | 913 | 452.578 | SrO |
| barium | 798 | 504.72 | BaO |
| zinc | 513 | 201.778 | ZnO |
| nickel | 533 | 241.758 | NiO |
| cobalt | 543 | 189.858 | Co3O4 |

**Limits.** The bench has one temperature for each salt and no rate. Cobalt nitrate begins to go at 100 to 105 °C and goes fastest at 270 °C; the second is used. Nickel nitrate passes through the nitrite, which is not shown. The density of Co3O4, 6.06 g/mL, is from its [unit cell](https://www.crystallography.net/cod/9005887.html).

## Nitrates that lose acid (2026-12-28)

| Crystal, nine waters | Loses weight fastest, °C | Lost in all, % | By the formula, % | Heat used, kJ/mol |
|---|---|---|---|---|
| iron(III) nitrate | 125 to 165 | 80.4 | 80.2 | 654.4 |
| aluminium nitrate | 130 to 170 | 86.1 | 86.4 | 700.4 |
| chromium(III) nitrate | 120 to 170 | 81.2 | 81.0 | 726.9 (estimate) |

**Losses.** [Vander Wall 1962, IDO-14597](https://www.osti.gov/servlets/purl/4741955), figures 1 to 3, warmed by 1.1 K a minute. The bench uses 150 °C for all three.

**Gases.** [Bureau of Mines RI 9146](https://stacks.cdc.gov/view/cdc/10316) found 84.2 % of the nitrogen of aluminium nitrate as nitric acid, and the rest as oxides of nitrogen. The bench gives all of it as acid. For iron and chromium this is by analogy.

**Heats.** From the formation enthalpies of the [NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf). They have none for the chromium crystal. It is worked out from its ions, with 44 kJ/mol for dissolving it, halfway between iron (49.3) and aluminium (38.6).

**Copper nitrate, three waters.** The [Smithsonian Tables 1920](https://archive.org/details/smithsphystables00smitrich) have it melt at 114.5 °C and decompose at 170 °C. [Nishiwaki and Kumasaki 2020](https://www.jes.or.jp/mag_eng/stem/Vol.81/documents/Vol.81,No.3,p.76-81.pdf) found basic copper nitrate where it was heated (p. 78), and CuO, NO2, oxygen and water where that is heated (equation 3), from 215 °C and fastest at 228 °C (table 2). They write NO2 for the first step as well. The bench gives nitric acid there, since water is still at hand.

**Basic copper nitrate, Cu2(OH)3NO3.** Formation enthalpy -860.4 kJ/mol: from -72.5924 for dissolving it in acid (minteq.v4.dat; wateq4f.dat has -17.35 kcal) and the ions of the NBS tables. Heat of the two steps: 221.6 kJ for a mole of the crystal, 216.2 for a mole of the basic nitrate. Density 3.38 g/mL from its [unit cell](https://www.crystallography.net/cod/9008310.html).

**Limits.** At 125 °C the iron melt held 2.4 to 2.6 nitrates for each iron, so a sixth of the acid had left. The bench keeps it until 150 °C. Chromium passes through CrO2.2 between 270 and 390 °C, which is not shown.

## Nitrites (2026-12-28)

| Nitrite | Goes from, °C | Heat used, kJ/mol | Leaves |
|---|---|---|---|
| sodium | 750 | 151.5 | Na2O |
| potassium | 800 | 189.1 | K2O |

**Reaction.** [Stern 1972](https://srd.nist.gov/jpcrdreprint/1.3253104.pdf), read on the pages: for potassium (p. 763) 2 KNO2 → K2O + N2 + 3/2 O2 "goes to completion" above 800 °C. For sodium (p. 767) the same reaction also goes on in air; nitrite and nitrate stand in balance from 600 to 750 °C, and the bench takes the upper end of that.

**Heats.** From the formation enthalpies of the [NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf).

**Limits.** Both begin to give off oxides of nitrogen much lower, sodium nitrite from 330 °C and potassium nitrite from 410 °C, and in air turn these back into nitrate. None of that is shown.

## Boiling points of mixed solutions (2026-12-28)

Potassium bicarbonate loses carbon dioxide as it boils, and then holds potash and bicarbonate side by side. At 15 mol of potassium in a kilogram of water, two thirds of the charge on carbonate, the ion model of pitzer.dat gives a boiling point 34 K above that of water and Raoult's law 11 K. Potash alone at that strength boils 15 K above water ([Smithsonian Tables 1920](https://archive.org/details/smithsphystables00smitrich), table 226). There is no measurement for the mixture here; that the bicarbonate acts as the carbonate does is an assumption.

## Heats of melting (2026-12-28)

**Halides.** [Bureau of Mines Bulletin 674](https://stacks.cdc.gov/view/cdc/219528) (Pankratz 1984, public domain), the line of phase changes under each table, read on the page images. Beside it the difference of NASA's records for liquid and crystal, where both are there; that is a check and not a source.

| Salt | Melts, K | kcal/mol | kJ/mol | NASA, kJ/mol |
|---|---|---|---|---|
| AgCl | 730 | 2.945 | 12.32 |  |
| AgBr | 700 | 2.030 | 8.49 |  |
| AgI | 831 | 2.250 | 9.41 |  |
| CaF2 | 1690 | 7.120 | 29.79 | 30.0 |
| CuCl | 696 | 1.693 | 7.08 |  |
| CuI | 868 | 1.896 | 7.93 | 7.93 |
| FeCl2 | 950 | 10.270 | 42.97 |  |
| FeCl3 | 577 | 10.300 | 43.10 |  |
| KI | 954 | 5.740 | 24.02 | 24.02 |
| NaI | 934 | 5.675 | 23.74 | 23.68 |
| LiBr | 823 | 4.220 | 17.66 | 17.66 |
| LiF | 1121.3 | 6.465 | 27.05 | 27.08 |
| MnCl2 | 923 | 9.010 | 37.70 |  |
| NiCl2 | 1304 | 18.467 | 77.27 |  |
| PbI2 | 683 | 5.600 | 23.43 | 23.4 |
| SnCl2 | 520 | 3.500 | 14.64 |  |
| ZnCl2 | 570 | 2.330 | 9.75 |  |

**Salts of oxygen acids and two oxides.** [NBS Circular 500](https://archive.org/details/circularofbureau500ross), series II, kcal/mol: silver nitrate 2.76, silver sulfate 4., lead sulfate 9.6, sodium sulfate 5.8, sodium silicate 12.5, potassium phosphate 8.9, sodium chlorate 5.4, ammonium nitrate 1.3. NASA's records give sodium sulfate 23.5 kJ/mol against 24.3 here, and ammonium nitrate 5.86 against 5.44. From [Bulletin 672](https://stacks.cdc.gov/view/cdc/219421): iron(II) oxide 7.491 (measured on Fe0.947O) and bismuth(III) oxide 4.000.

**Organic solids.** [International Critical Tables, vol. V](https://archive.org/details/international-critical-tables_1929_5), pp. 133-134, kJ/mol: benzoic acid 17.3, phenol 11.4 (undercooled, at 25 °C), menthol 12.2, 2-naphthol 18.8.

**Left out, because two sources disagree and no third was opened.** Lithium sulfate (Circular 500: 12.6 kJ/mol, NASA: 9.3), barium hydroxide (14.2, 16.0), boron oxide (22.0, 24.6). Zinc chloride was the warning: the circular prints 5.5 kcal/mol and Bulletin 674 prints 2.330. Palmitic acid stands in the Critical Tables with a melting point of 55 °C, 8 K too low, so its heat was not taken. The heat of cobalt chloride in Bulletin 674 is an estimate.

**Melts of these salts with others** count as ideal, with crystals that stay apart. No pair of them was looked up.

## Magnesium sulfate (2026-12-28)

MgSO4 → MgO + SO2 + ½ O2 takes 386.4 kJ/mol ([NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf)) and gains 286.1 J/(mol K), so its gases reach one atmosphere at 1350 K. [Stern and Weise 1966](https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds7.pdf), p. 20, melt it at 1400 K. Sulfur trioxide, of which there is some at that temperature, is not shown.

## Dry baking soda (2026-12-28)

2 NaHCO3 → Na2CO3 + H2O + CO2 takes 91.60 kJ when the water stays liquid and 135.61 kJ when it leaves as steam ([NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf)). The bench lets it leave when the powder is dry. At 80 °C water has a vapour pressure of 0.47 atm, so gas made half of steam and half of carbon dioxide is all but dry; the tenth that could stay liquid is neglected.

## Vapour over sulfuric acid (`acid_vapour`, 2026-12-28)

Lines A and B of Greenewalt's table (International Critical Tables III, p. 303), `log10 p = A - B/T`. They give back the printed pressures at 25 °C (35 °C for 95 %) within 1 % at eleven strengths, 1.6 % at 65 and 35 %, 2.6 % at 55 %, 3.7 % at 45 %. The strength of 25 % has no line and was kept as a check: read between 20 and 30 % it is within 3 % of the printed 19.4 mmHg.

## Soda and Glauber's salt (`SOLID_GIBBS`, 2026-12-28)

Read off the page images of the NBS tables (J. Phys. Chem. Ref. Data 11 (1982), Supplement 2), pp. 2-306, 2-307, 2-313 and 2-314, kJ/mol: Na2SO4 -1270.16 and with ten waters -3646.85; Na2CO3 -1044.44, with one water -1285.31 and with ten -3427.66. The crystal with seven waters (-2714.2) is not on the shelf. The tables note that enthalpy, Gibbs energy and entropy of these crystals do not quite agree with each other.

## Dry forms of hydrates (2026-12-28)

Read on the page images of the NBS tables (1982), formation enthalpies at 298.15 K in kJ/mol; PDF page in
brackets: K2C2O4 -1346.8 [348], (NH4)2C2O4 -1123.0 [114], CaC2O4 -1360.6 [280], MnC2O4 -1028.8 [201],
Zn(CH3CO2)2 -1078.6 [150], Cu(CH3COO)2 -893.3 [166], Pb(CH3CO2)2 -963.83 [129], FePO4 -1297.5 [188],
NaCH3CO2 -708.81 with a Gibbs energy of -607.18 [323], its trihydrate -1328.6 (Gibbs) [324].

| Salt | ΔfH° | ΔfG° | S°, J/(mol K) | Cp, J/(mol K) | PDF page |
|---|---:|---:|---:|---:|---:|
| KAl(SO4)2 | -2470.2 | -2240.0 | 204.6 | 192.97 | 352 |
| KAl(SO4)2·12H2O | -6061.8 | -5141.0 | 687.4 | 651.03 | 352 |
| NH4Al(SO4)2 | -2352.2 | -2038.2 | 216.3 | 226.44 | 137 |
| NH4Al(SO4)2·12H2O | -5942.37 | -4937.20 | | | 138 |
| Al2(SO4)3 | -3440.84 | -3099.94 | 239.3 | 259.41 | 137 |

Potassium alum with three waters stands in the same table and is not in the registry yet.

What follows from them, against observation:

| Step | Worked out, °C | Seen |
|---|---:|---|
| MnC2O4·2H2O dries | 120 | about 120 °C, kinetic study, search excerpt |
| Zn(CH3COO)2·2H2O dries | 100 | 100 °C, Wikipedia |
| CaC2O4·H2O dries | 219 | onset 132 °C in dry nitrogen, which carries the steam off |

Calcium oxalate gives up carbon monoxide from 728 K, the mean of seven laboratories (706 to 754 K) in
nitrogen at 10 K/min: [round robin of NIST](https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=935144),
Table 9. For potassium oxalate (500 °C) and manganese(II) oxalate (215 °C) the temperatures are quotations of
Wikipedia, which names the papers; those were not read. Wikipedia's page on potassium oxalate carries a notice
that parts may be machine-written, so its value is weak; three search excerpts put the change at 500 to 582 °C.

## Vapour over sulfuric acid (`acid_vapour`, 2026-12-28)

Lines A and B of Greenewalt's table (International Critical Tables III, p. 303), `log10 p = A - B/T`. They give back the printed pressures at 25 °C (35 °C for 95 %) within 1 % at eleven strengths, 1.6 % at 65 and 35 %, 2.6 % at 55 %, 3.7 % at 45 %. The strength of 25 % has no line and was kept as a check: read between 20 and 30 % it is within 3 % of the printed 19.4 mmHg.

## Soda and Glauber's salt (`SOLID_GIBBS`, 2026-12-28)

Read off the page images of the NBS tables (J. Phys. Chem. Ref. Data 11 (1982), Supplement 2), pp. 2-306, 2-307, 2-313 and 2-314, kJ/mol: Na2SO4 -1270.16 and with ten waters -3646.85; Na2CO3 -1044.44, with one water -1285.31 and with ten -3427.66. The crystal with seven waters (-2714.2) is not on the shelf. The tables note that enthalpy, Gibbs energy and entropy of these crystals do not quite agree with each other.

## Twelve more lowest points (2026-12-28)

Four are printed in [Seidell 1919](https://archive.org/details/2ndsolubilitieso00seiduoft), read on the page images:

| crystal beside ice | °C | printed | mol per kg of water | page |
| --- | --- | --- | --- | --- |
| NH4Br | -17 | 47.3 g per 100 g of water | 4.829 | 40 |
| LiOH | -18 | 11.2 g in 100 g of the solution | 5.267 | 373 |
| K2C2O4·H2O | -5.88 | 19.43 g in 100 g of the solution | 1.451 | 551 |
| Na2S·9H2O | -10 | 9.34 g in 100 g of the solution | 1.320 | 672 |

Lithium hydroxide crystallises with one water there; the shelf has the dry one, and it stands in.

Eight were **worked out and not measured**: Ag2SO4 (-0.09 °C), KClO4 (-0.18), Na3PO4·12H2O (-0.43), KIO3 (-0.72), (NH4)2C2O4·H2O (-0.74), KClO3 (-0.87), Na2C2O4 (-0.88) and Li2CO3 (-0.89). The solubility is run on below 0 °C as it goes between its first two readings, and meets the freezing point by the law of Debye and Hückel without a term for the salt. The same sum comes within 0.15 K of the measured points above -1 °C (`the_points_worked_out_are_that_sum_and_it_gives_back_measured_ones`). It is not used for stronger solutions, where the law fails.

**Heats of solution** of five oxalates, kJ/mol, from formation enthalpies in the [NBS tables 1982](https://srd.nist.gov/JPCRD/jpcrdS2Vol11.pdf): Na2C2O4 12.6, K2C2O4 17.1, K2C2O4·H2O 29.0, (NH4)2C2O4 33.1, (NH4)2C2O4·H2O 49.8. The sulfide ion S-2(aq), 33.1 kJ/mol, is on p. 2-56.

**Heat balance.** 71 salts in 20 g of water, cooled by 15 kJ until all is solid. What went off is compared with the heat of freezing the water, the heat of solution and the heat capacities of the solids. For 67 of them the two agree within 0.002 kJ. Soda and cobalt chloride are 0.01 kJ off and lithium hydroxide 0.03. Potassium thiocyanate is 3.5 kJ off: the registry stocks it as a reagent already dissolved, so nothing charges the 24.2 kJ/mol its crystals would take. This checks that the bookkeeping is consistent, and not the values. One cause of what is left: the heats of an ion are taken from the first database that has them and not from the one that worked out the solution. They differ by up to 2 %.
