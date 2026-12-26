# What other tools do, and what to validate against

**An economist can already choose among general frameworks, a few complete macroeconomic models, and fast engines for learning. What this project can add is the experiment around the model: exact replay, audited accounts, and paired counterfactuals over many worlds.** This note supports gates 8 to 11 of the [roadmap](../ROADMAP.md). Figures are the cited authors', on their hardware and models, and say nothing about this engine. Read in December 2026.

## Other tools, and what follows for this one

| Tool | What its authors offer | What follows here |
| --- | --- | --- |
| [Agents.jl, NetLogo, MASON, Mesa](https://github.com/JuliaDynamics/ABMFrameworksComparison) | General frameworks in which researchers write their own rules. The public comparison runs the same models in each. On the large Schelling model Mesa 3.2 takes 27 times as long as Agents.jl 6.2, NetLogo 14 times, MASON 1.5 times. | A fixed set of audited mechanisms is less general, and the documentation has to say so. Schelling in that comparison is a candidate for a fair speed test in gate 10. |
| [krABMaga](https://www.jasss.org/27/2/4.html) | A general framework in safe Rust with parallel, distributed and cloud model exploration. The paper reports the lowest running time in all but one tested scenario. | Rust and safety are not what sets this project apart. |
| [FLAME GPU 2](https://developer.nvidia.com/blog/fast-large-scale-agent-based-simulations-on-nvidia-gpus-with-flame-gpu) | On an A100, over 1,000 times the speed of the next simulator for flocking, but 18 times for Schelling, which its authors call highly serialized because movers compete for cells. | Movement here has the same conflicts. Expect the smaller figure to be the relevant one, and measure before promising anything. |
| [BAM Engine](https://bamengine.org/) | The macroeconomic model of [Delli Gatti et al.](https://doi.org/10.1007/978-88-470-1971-3) in Python on `NumPy` arrays, with validation against stylized facts, Morris screening, and calibration. | The closest in purpose. It implements a published model, which this engine does not, and is ahead in calibration. Gates 9, 11 and 13 address that. |
| [ABIDES-Economist](https://arxiv.org/abs/2402.09563) | Households, firms, a central bank and a government, with learned behavior checked against stylized facts. | A survey of stylized facts to draw on in gate 13. |
| [EconoJax](https://www.ifaamas.org/Proceedings/aamas2025/pdfs/p1679.pdf) | A smaller AI Economist in JAX. Training 100 agents takes minutes instead of days. | Learning at scale is served elsewhere, which supports not extending it here. |

Not reviewed again: BeforeIT.jl, AgentTorch, and Mesa and NetLogo as research tools are in [`literature.md`](literature.md). Repast, GAMA, parallel discrete-event simulation, and incremental counterfactuals are still to be read before gates 11 and 14.

## Results that a correct implementation must reproduce

Gate 9 accepts a reference model only if it recovers a number that somebody else derived or published.

- **Random exchange of money.** [Drăgulescu and Yakovenko (2000)](https://doi.org/10.1007/s100510070114) show that when pairs exchange random amounts and total money is conserved, money follows an exponential distribution with the mean as its temperature. An exponential distribution has a Gini coefficient of exactly 1/2. Both the coefficient and the shape can be tested.
- **Yard-Sale exchange.** Two people bet a share of the poorer one's wealth on a fair coin. [Boghosian and coauthors](https://arxiv.org/abs/1511.00770) derive for small bets that the Gini coefficient always rises, with all wealth in one hand in the limit. With redistribution toward the mean at a rate τ per unit of their time, their numerical solution settles near 1 / (1 + 2.3682 τ^0.5943). The whole curve is a target. The derivation assumes many people and small bets, so agreement has to be shown as both limits are approached. Whole units of money cannot represent small bets of the poor, which makes this model a test of numerical precision as well.
- **Segregation.** On a board of 13 by 16 with about 30% empty cells and two equal groups, [Schelling (1971)](https://doi.org/10.1080/0022250X.1971.9989794) reports like neighbors outnumbering unlike ones by four to one or more when people demand half of their neighbors to be like them, and by less than 1.5 to one when they demand a third. He moved people by hand to the nearest satisfactory place and warns that his samples are small. The [NetLogo version](https://ccl.northwestern.edu/netlogo/models/Segregation) differs: people move at random until content, and a demand of 30% ends near 70% like neighbors. The two rules must not be confused.
- **Sugarscape.** The engine moves everybody at once and does not replace the dead, so it is a variant of the book. A reproduction needs the book's sequential movement and replacement, which means another activation regime and not another setting. The [published reconstruction](https://jasss.soc.surrey.ac.uk/12/1/6/appendixB/EpsteinAxtell1996.html) is the reference.

The first two have no map, and none of the four has a market. Forcing them into the engine's tick would add settings that no economy uses, so they belong in a crate of their own that shares its random draws, statistics and experiment tools.
