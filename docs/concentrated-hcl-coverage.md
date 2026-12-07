# Concentrated hydrochloric acid coverage

The shipped PHREEQC Pitzer fit for HCl has a stated range of about
6 mol/kg water. Outside that range, the solver withholds aqueous pH,
speciation, saturation, dissolution, precipitation and reaction heat.
The poured inventory and any changes from independent supported solvers stay
in the vessel. [Shipped parameter ranges](activity-model-range-coverage-20261109.md)

Nichols and Taylor's 2003 report presents an association-based Pitzer model
with explicit neutral HCl association. It describes the chloride system up
to 16 mol/kg at atmospheric pressure and 0–110 °C. Its HCl–KCl solubility
regression is supported most directly at 25 °C. Table 6 gives a measured KCl
saturation molality of 0.300 at 15.772 mol/kg HCl and 25 °C. The 37% stock
alone is about 16.1 mol/kg HCl. After adding KOH, the bench case would have
about 15.8 mol/kg excess HCl and 0.238 mol/kg total KCl after ideal
stoichiometric neutralization. That is
about 16.04 mol/kg on the report's stoichiometric ionic strength scale,
close to the fit boundary. Testing the reported warmer result requires
measurements at a matching temperature and composition. [Nichols and Taylor, report INEEL/EXT-03-01167](https://inldigitallibrary.inl.gov/content/uploads/50/2026/04/3318196.pdf#page=96)

The report was prepared by a DOE contractor. The library's item-specific
rights record leaves copyright status undetermined. Redistribution terms for
the report, compiled parameter tables, and an ASPEN model file require
confirmation from the rights holder. An independent implementation of the
published method can use independently sourced measurements with its own fit
and validation record. [UNT rights record](https://digital.library.unt.edu/ark:/67531/metadc879391/citation/) · [US Copyright Office on scientific methods and formulas](https://www.copyright.gov/circs/circ31.pdf)

Noble, Shanks and Bauer's public-domain Bureau of Mines report provides an
independent KCl–HCl–water solubility benchmark in Table B-4 and Figure 12 at
20, 40 and 60 °C, including high-acid points. Those data can test solid
partitioning. Hydrogen-ion activity and reaction heat need separate
measurements. Potter and Clynne's USGS measurements cover
20–85 °C up to 20% HCl by mass and provide overlapping checks at lower acid
concentrations. [Bureau of Mines RI 8991](https://stacks.cdc.gov/view/cdc/10707) · [Potter and Clynne, 1980](https://www.usgs.gov/publications/solubility-nacl-and-kcl-aqueous-hcl-20-85degc)
