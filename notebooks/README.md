# Notebooks

Six questions, each answered with a few lines of Python, a table, a figure, and what the answer does not
show. All of them run in under ten seconds on four hardware threads.

1. [Does inequality emerge among equals?](1_inequality.ipynb)
2. [Is it an advantage to be born on rich land?](2_geography.ipynb)
3. [Who gains from trade?](3_trade.ipynb)
4. [Does inheritance keep families rich?](4_inheritance.ipynb)
5. [What would have happened under another tax?](5_reform.ipynb)
6. [Who gains when machines do the work?](6_automation.ipynb)

```sh
pip install './crates/python[plot]' jupyterlab
jupyter lab notebooks
```

The numbers in the text belong to model version 5. CI runs every notebook but does not compare them.
