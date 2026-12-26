# Notebooks

Questions, each answered with a few lines of Python, tables, figures with 95% intervals over worlds, and
what the answer does not show. On four hardware threads the first six run in under ten seconds each, and
the others in under a minute, except the calibration, which takes about five.

1. [Does inequality emerge among equals?](1_inequality.ipynb)
2. [Is it an advantage to be born on rich land?](2_geography.ipynb)
3. [Who gains from trade?](3_trade.ipynb)
4. [Does inheritance keep families rich?](4_inheritance.ipynb)
5. [What would have happened under another tax?](5_reform.ipynb)
6. [Who gains when machines do the work?](6_automation.ipynb)
7. [Who pays for a basic income?](7_basic_income.ipynb)
8. [Does a progressive tax pay for a basic income more fairly?](8_progressive.ipynb)
9. [Does it matter who may open a firm?](9_competition.ipynb)
10. [When does credit help, and when does it fail?](10_credit.ipynb)
11. [Which settings decide how unequal a sugarscape becomes?](11_sensitivity.ipynb)
12. [Can a calibration find what made its data, and how close does it come to the United States?](12_calibration.ipynb)

```sh
pip install './crates/python[plot]' jupyterlab
jupyter lab notebooks
```

The numbers in the text of 1 to 10 belong to model version 8, and those of 11 and 12 to version 9. CI runs every
notebook but does not compare them.
