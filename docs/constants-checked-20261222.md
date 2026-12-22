# Constants checked against their sources (2026-12-22)

One table per check. "Read" names what was actually opened: the original page, or only an abstract or a secondary account. A constant that was not read in its original keeps the label Quoted or Estimate in the code.

## Room-temperature solubilities (`data/registry/bulk/reagents-v1.tsv`, column `sol20`)

Source: A. Seidell, *Solubilities of Inorganic and Organic Compounds*, 2nd ed., Van Nostrand, New York 1919 (public domain). Read: OCR text of the scan. Values are grams of anhydrous salt per 100 g of water; where the book gives grams per 100 g of saturated solution, the value is converted and the original is shown.

| salt | value | °C | as printed |
|---|---|---|---|
| Na3PO4 | 11 | 20 | per 100 g water |
| Na4P2O7 | 6.23 | 20 | per 100 g water |
| Na2S2O3 | 70.07 | 20 | 41.20 % of solution |
| Na2S | 18.1 | 18 | 15.30 % of solution |
| Na2B4O7 | 2.8 | 21.5 | per 100 g water |
| Na2SO4 | 19.4 | 20 | per 100 g water |
| NaCH3COO | 46.5 | 20 | per 100 g water |
| KAl(SO4)2 | 5.9 | 20 | anhydrous; the 11.4 used before counts the hydrate |
| KCr(SO4)2 | 12.51 | 25 | per 100 g water |
| NH4Fe(SO4)2 | 44.15 | 25 | per 100 g water |
| Mg(NO3)2 | 73.4 | 18 | 42.33 % of solution |
| Ca(NO3)2 | 129.3 | 20 | 56.39 % of solution |
| SrCl2 | 52.9 | 20 | per 100 g water |
| BaCl2 | 35.7 | 20 | per 100 g water |
| Ba(OH)2 | 3.89 | 20 | 3.74 % of solution |
| AlCl3 | 69.9 | 15 | 41.13 % of solution |
| ZnSO4 | 57.9 | 25 | per 100 g water |
| Zn(NO3)2 | 115.1 | 18 | 53.50 % of solution |
| Zn(CH3COO)2 | 34.7 | 25 | 30.80 % of dihydrate; the decimal point is lost in the OCR text |
| CuCl2 | 75.6 | 17 | 43.06 % of solution |
| Cu(NO3)2 | 127.4 | 20 | per 100 g water |
| FeCl2 | 66.2 | 22.8 | 39.82 % of solution |
| FeCl3 | 91.85 | 20 | per 100 g water |
| FeSO4 | 26.56 | 20.1 | per 100 g water |
| NiSO4 | 37.9 | 22.6 | per 100 g water |
| NiCl2 | 64.2 | 20 | 39.1 % of solution |
| Ni(NO3)2 | 94.5 | 18 | 48.59 % of solution |
| CoSO4 | 36.21 | 20 | per 100 g water |
| CoCl2 | 50.4 | 20 | 33.5 % of solution |
| MnCl2 | 73.9 | 20 | per 100 g water |
| Pb(CH3COO)2 | 55.04 | 25 | per 100 g water |
| oxalic acid | 9.52 | 20 | 8.69 % of solution |

Limits of the model that uses them (`derived::undissolvable_moles`): one value per salt, applied between 10 and 35 °C without a temperature slope; outside that range these salts still dissolve without a limit. A common ion does not lower the limit, and a solution that cools or dries past it does not crystallise the salt again.

Left empty, no value read that could be used: Rochelle salt (the book's data disagree), K3PO4, K2C2O4, Al(NO3)3, Cr(NO3)3, CrCl3, Fe(NO3)3, ammonium molybdate, copper(II) acetate, sodium citrate.
