# Architecture

`crates/engine` is the economy, a pure transition over integers. `crates/metrics` observes it. `crates/classics` holds published models to test methods on. `crates/learning` lets outside policies play batches of worlds, and `crates/python` hands them to Python. `crates/experiments` owns files, threads, clocks and the tracing subscriber, and `bin/sugarscape` starts it. `crates/dst`, `crates/fuzz` and `crates/e2e` attack all of these. The decisions below describe model version 10.

## Why start again?

The earlier Python model, from Mary C. Boardman's [TurtleScape](https://github.com/marycboardman/TurtleScape), was removed from the tree after commit [`40e3332`](https://github.com/mw2000/sugarscape/tree/40e3332cf518f065f9fb950741921a2d10ae52ff/legacy), which the file names below refer to. In `main.py` the constructor receives one draw per trait for the entire cohort. The simulation loop calls the same instance repeatedly. In `sugarscape.py`, CSV identity is the current list index, births ignore the birth flag and can follow a failed survival check. `Agent()` lives at most ten years, below the minimum parental age of twenty. The children list retains dead objects and only age deaths trigger transfers. `agent.py` creates food from independent draws multiplied by vision and adds UBI without debiting any account. There is no position, rival stock or action interface. These are code-path findings, not estimates of bias.

## ADR 1: the order of a tick

Use contiguous row-major cells and living agents sorted by identity. Identities count up and are never reused. Founders get distinct cells, independent traits, age zero and the same endowment of each good and of money; cells start full. With `mixed_ages`, each founder instead starts at any age below their lifespan with equal chances, so that the first generation does not die at once. Sugar has terraces around two maxima. Spice, when configured, has them in the other two corners. The scattered map shuffles each good's capacities, so the two maps differ only in arrangement. Hiring and every mechanism after step 5 are off by default. Each tick:

1. **Renew.** Remove up to the shock amount of each good per cell, then grow to the local cap at the configured rate.
2. **Propose.** From the same occupancy image, choose among home and vacant cells along four cardinal rays. Maximize value, then minimize distance. Among cells that are still equal, each agent has a random order of the four directions for this tick; with `ties = "index"`, the lowest row-major index wins instead. With one good, value is sugar. With two, it is `m1 * w2 * sugar + m2 * w1 * spice` for metabolisms `m` and holdings `w`: units weighted by the agent's marginal rate of substitution. An agent with a path of its own takes that instead, as in ADR 8. Occupants do not block sight. Bounded edges stop a ray; toroidal edges wrap.
3. **Hire.** Firms and agents without a path of their own meet at a labor auction, as in ADR 9. Those hired stay home. Firms then produce as far as their materials reach, as in ADR 18, wear out capital, and invest.
4. **Move.** The highest seeded priority wins each destination (larger ID breaks ties). Losers stay. No swaps or fallback search. This avoids order-dependent access to vacated land.
5. **Live.** Harvest everything on the cell, unless employed, and eat up to metabolism. Agents left without any one good, or as old as their lifespan, die and leave the map.
6. **Bequeath.** The bank pays the deposits of the dead into their estates. With inheritance, split each estate, good by good, equally among the children still alive after step 5; leftover units go to the eldest, one each. Without inheritance or heirs, destroy it. Cash with heirs pays the estate tax and is then split the same way; cash without heirs falls to the treasury, or is lost where there is no government. A firm goes whole and untaxed to the eldest child, or else to anyone alive by lot.
7. **Trade.** Every pair of agents on adjacent cells bargains once, as in ADR 5.
8. **Breed.** In descending order of a seeded draw, each agent of fertile age holding more than one endowment of every good pairs with the eligible adjacent agent of the highest draw. Their child takes the free cell next to either of them with the most goods, by lot among equals; without one there is no birth. The parents pay the child's endowment, half each, the proposer the odd unit. The child takes each trait from either parent by a fair draw. Nobody has two children in a tick. There are no sexes. Newborns have no cash.
9. **Exchange.** Auction sugar, then spice, against money among all agents and firms, as in ADR 6. Firms that need the good as materials bid for it, as in ADR 18. Repeat until a round sells nothing or the configured number of rounds is reached.
10. **Reckon.** Firms pay the bank and their owners, owners close firms, and the bank pays the public, as in ADR 10. Where people save, the bank first pays interest on deposits, and afterwards savers bring their deposits back to their share, as in ADR 16. Then new firms open, as in ADR 12.
11. **Govern.** When the number of the new tick is a multiple of the period, hold any vote, assess taxes and pay transfers, as in ADR 7.
12. **Audit.** Recount every account and reconcile each on its own. Transfers within an account, such as inheritance, barter and sales between agents, appear in no equation, so any leak in them breaks one.

| Account | Opening plus | equals closing plus |
| --- | --- | --- |
| land, per good | regrown | destroyed, harvested |
| hands, per good | harvested, supplied, refunded, returned | consumed, expired, staked, delivered |
| firms' stocks, per good | produced | supplied, invested, refunded, wholesale |
| materials, per good | delivered, wholesale | used, returned |
| capital | invested, staked | worn, scrapped |
| agents' cash | transferred, wages, dividends, distributed, refunded, withdrawn, purchases | taxes, escheated, lost, takings, staked, deposited |
| firms' cash | takings, lent, staked | wages, dividends, interest, repaid, refunded, purchases |
| treasury | taxes, escheated, issued | transferred |
| the bank's vault | interest | distributed, covered, deposit interest |
| deposits | deposited, deposit interest | withdrawn |
| the bank's deficit | defaulted | covered |
| debt | lent | repaid, defaulted |

This differs from sequential activation and random replacement in [NetLogo](https://ccl.northwestern.edu/netlogo/models/Sugarscape3WealthDistribution), and from the book in that fertile neighbors need no opposite sex. Mortality selects survivors, so report population with inequality.

## ADR 2: isolate the transition

The engine owns no clock, files, threads or subscriber. A counter mixer keyed by seed, tick, identity and purpose isolates terrain, placement, traits and conflict draws, so changing the range of one trait leaves every other draw alone. See [Random123](https://www.thesalmons.org/john/random123/) for the design principle; our mixer is not a validated independent-stream generator. Only mixing wraps. Scalar integer transitions define the reference; floating-point statistics never feed back. The CLI owns experiment scheduling, persistence and diagnostics. Compare canonical snapshots on the same model version and locked toolchain on 64-bit little-endian hosts. No promise of cross-version file compatibility or bit-identical floating-point analysis across platforms.

## ADR 3: parallelize replications first

Workers take whole seeds and share nothing mutable but a counter, so the number of workers cannot affect a result. Studies use only this, because separate worlds never wait for each other.

One large world can also use threads. The engine starts none; `act` takes a `Workers`, through which the caller lends them. Only work that reads one image of the world is shared: choosing cells, computing the least acceptable wages, and pricing orders. The parts are joined in order, so neither the number of threads nor their timing can reach a result. Everything that changes the world, from claims to the audit, stays on one thread, and that share limits the gain. DST runs a second engine that cuts the work into one to seven parts and finishes the last part first, and E2E compares fingerprints from one thread and three.

A branched study founds each seed's world once, under the first arm's settings, and runs its arms as a tree. Arms share every stretch of the past in which they meet the same shocks and interventions, and the world is copied where they part, so an arm whose changes extend another's branches off it later. At the branch an arm whose settings differ from the first arm's takes the differences as interventions, as in ADR 17. Settings that shaped the shared past itself, such as traits, the map, or the existence of a market, cannot change, and the study refuses an arm that differs in one and names it. Neither can a government with a vote, because the vote has moved the tax by then and no file says what to keep. A manifest records the world as founded and every intervention with its tick. Replay always starts from tick zero, which also checks that copying changed nothing. The root span of the work is a seed, since its arms share it.

## ADR 4: measure the kernel separately

Use locked release builds. Report actual live agent steps, grid density, latency quantiles, resident memory and CPU time. Separate setup, stepping, snapshot and replay; vary population at fixed density. Trace phase spans separately because instrumentation perturbs timing. Never extrapolate a GPU or parallel result from scalar measurements.

What the measurements decided, on the machine described in the README:

- **Layout.** Goods and occupancy lie in separate arrays. Before agents choose, each good is copied into a layer that shows nothing under an agent, so looking at a cell reads one small number. Holding both goods of a cell side by side instead gave no gain with one good. Reading occupancy beside the land, without the layer, would save 16 bytes per agent and a pass over the map, but made a tick 0.54 times as fast at a thousand founders and 0.84 times at a million, with the same histories.
- **Order.** Agents are kept by identity, which is random on the map, so choosing in that order missed the cache on almost every cell. Before they choose, agents are now counted into blocks of cells, about eight to a block, with a copy of their slot, identity, home and sight. They choose, claim, move and harvest block by block, and eat in the order of identities. A claim is a maximum over priority and identity per cell, so the order of claims cannot matter, and the map holds the place of the leading claimant among the sorted agents, whose priority is then near at hand. At a million founders a tick became 2.2 to 2.6 times as fast on one thread. At a thousand, where everything fits in cache, it is 6% slower in 15 interleaved runs. The copies cost 28 bytes per agent. Commits `5188a1d` and `6a5b91b` give the measurements.
- **Draws.** A draw mixes the seed, then the purpose, then the tick and the entity. Loops that take one draw per agent mix the first two once, for the same values, which gained 4 to 5% in three of four sizes.
- **Auctions.** An agent's prices change only when it trades, so a round renews only those of the last traders and sorts only orders that can matter.
- **SIMD.** The score of a cell in a world with one good is a single integer, compared without branches. Compiling for the native processor, AVX-512 included, gained 4 to 13% in one trial, close to the noise, so the build stays portable. There is no code with explicit vector instructions.
- **GPU.** None was available, so none was measured, and none is built; gate 14 rests on this account. After the changes above, choosing, claiming, and moving with the harvest take 86% of a tick at a million starving founders and 92% at ten million fixed ones (`benchmark --phases`), so a device that did them in no time would make a tick at most 7.1 and 12 times as fast, before any transfer. They are the parts a device could take whole: choosing reads one image of the world, a claim is a maximum per cell that atomic operations give in any order, and moves write distinct cells, so the histories could stay identical. The view, occupancy and land these phases touch hold 48 MB at a million founders. A device would have to receive the view and return occupancy and land every tick, unless the map stayed on it, and then renewal and the audit would have to follow. With every mechanism on, the same phases take 19% of a tick at 100,000 founders and the auctions 51%, so there a device would gain at most 1.2 times. On the CPU, four threads make a tick 1.36 times as fast at a million founders, 1.33 times at ten million, and 1.39 times with every mechanism at a million, with the same fingerprints; at gate 7 they made it 1.9 times as fast, because one thread was then slower. Still to measure on hardware: the kernels, the transfers, and the memory of any GPU.
- **Not tried.** Sparse grids, NUMA placement, and event-driven ticks. The benchmarks have four cells per founder and one memory node, where none of these is likely to matter. Worlds above 16.7 million founders at four cells each exceed `Config::CELLS_MAX`, and at about 200 bytes per agent 100 million would need some 20 GB, more than the 7.8 GiB of the machine in the README.

## ADR 5: barter in whole units

Preferences are Cobb-Douglas with metabolisms as exponents, as in the book, where trade happens at the geometric mean of two marginal rates of substitution. Fractional prices would need floating point or rounding that can hurt one side, so a deal is one unit of one good for a whole number of units of the other. The most a buyer pays, and the least a seller takes, are the prices at which their marginal rate *after* the deal equals the price. Because the rate moves steadily toward the price during the exchange, both strictly gain, and nobody trades away a last unit. The deal settles at the rounded-down geometric mean of the two limits, sugar deals are tried before spice deals, and a pair repeats until no deal remains or it reaches the configured limit. The test oracle finds the same prices by trying all of them, and checks both gains in floating point.

Barter has no market price. The ratio of traded spice to traded sugar is a volume-weighted average over neighbors who may disagree.

## ADR 6: a call auction, open to all

Money is a separate stock of whole units, not a good on the land. It enters the same preferences as a good with metabolism `thrift`, because agents who live by eating need some reason to hold it. This stands in for the motive to save; it does not explain it, and it pins the price level to the amount of money per head.

Each auction trades at most one unit per agent. Everyone submits the highest price they would pay and the lowest they would accept, both computed as in ADR 5 at the rate after the deal, so a sale at any price between the two leaves both sides strictly better off. Orders are truthful by rule, not by strategy. A buyer's limit already covers the sales tax. The highest bids meet the lowest asks while they cross; equal prices go to the higher seeded draw. Nobody can match themselves, because an agent's bid is always below its own ask.

`uniform` settles every pair at one price, the middle of the interval at which exactly the matched orders want to trade. `discriminatory` settles each pair at its own midpoint. Firms sell alongside agents, as in ADR 9. The auction is global: unlike barter, it ignores distance and delivers at once. That is the strongest assumption in the model, and it is why a market is a separate setting. Costs of trading exist only as a sales tax.

The oracle finds each limit by bisecting on willingness, lists every clearing price, and checks both gains in floating point.

## ADR 7: public accounts

A government owns one account, the treasury, and can spend only what is in it. Its sources are taxes, cash without heirs, and money it creates up to `mint` per period; its only use is transfers. It cannot borrow, buy goods, or employ anyone, and there is one government per world. Firms pay no tax of their own.

At each assessment every agent first pays income tax on its auction revenue, wages, dividends and payments from the bank since the last one, by marginal brackets, then wealth tax on the money left, deposits included. Sales tax and estate tax are collected as they arise. Income is revenue, not profit, and harvests, barter, transfers and bequests are not income. Taxes round down to whole units. Tax beyond an agent's cash and deposits is forgiven and reported as `uncollected`, so no one owes money.

The promise is `transfer` per person, to everyone or to those with less cash than `below`. Money is created only if the treasury falls short of the promise. If the funds are still too small, everybody's payment is cut alike, the gap is reported as `shortfall`, and the indivisible remainder stays in the treasury. An unfunded basic income therefore cannot occur, unlike in the Python model.

## ADR 8: decisions from outside

A tick accepts either no actions or one per living agent. An action can name a path, a thrift, a markup, or any part of these; what it leaves open follows the rules above, so a mixed population needs no second code path and no actions at all give the same history as before. Everything else stays involuntary: agents eat, bargain, bid and have children by rule. A thrift is this tick's weight of money in ADR 6, so it is a savings decision that cannot break an account. A markup raises the agent's lowest acceptable price by a share of it, rounded up, so a sale still leaves the seller better off. The rule sells at any acceptable price and ignores the income tax on it; the markup is what lets an agent respond. Thrift and markup also apply to the least acceptable wage, and an agent with a path does not look for work, so agents can respond to a tax by working less.

Path 0 stays home. Path `1 + 4 * (distance - 1) + direction` leads along a ray, with directions west, east, north and south, so a number means the same for agents with different sight. An agent may name any free cell it sees. It still loses the cell to a claimant with a higher draw, and then stays. The engine refuses a whole tick for one illegal action and leaves the state unchanged. The batch above it turns a closed path into staying home, because the checkers of Gymnasium and PettingZoo sample without a mask.

An intervention of ADR 17 replaces a government's policy between ticks. The period, the mint, and any vote are fixed when the world is founded: they are the budget rules a planner works under, and the bound on money in a snapshot depends on them. The policy in force is part of the state.

Actions are not stored in a snapshot, and there is no file format for them. A learned run is reproduced by its policy and seeds, not by `replay`. Python exchanges whole tables with Rust, never single agents. Threads take whole worlds, as in ADR 3.

## ADR 9: firms and a labor auction

Firms turn labor and capital into goods, a fixed number of them unless ADR 12 applies; with two goods they make them by turns. Output is `productivity * sqrt(work) * capital^(1/4)`, rounded down once per tick. Work is the crew plus `automation` times capital, so machines replace labor one for one at that rate and the value of a further worker falls as machines are added. This is a one-task version of automation in [Acemoglu and Restrepo](https://doi.org/10.1257/aer.20160696), without the new tasks for people that offset it there. Returns to scale decrease, because otherwise machines that work alone would grow without limit; what is left after wages and capital is rent to the owner. `automation` starts at tick `arrival`, and until then arms that differ in it share their history.

A job lasts one tick and costs the worker that tick's harvest. Its least wage is what the harvest on its chosen cell is worth in money, at the marginal rate of ADR 6 before the harvest and rounded up for each good. That is a first-order estimate, unlike the exact limits in the auctions, and it ignores that others may win the cell. Nobody works who would starve without a harvest. Firms bid the value of what each further worker adds at the last price, at most the bid for the worker before, and at most an equal part of their cash and credit. The auction clears at one wage as in ADR 6, where a firm that would hire one more person than there are counts as an unserved bidder. No firm can owe a wage it cannot pay.

Capital is made of the firm's own product. After producing, a firm loses the worn share, rounded down. It then replaces that and adds a tenth, or at least one unit, as far as its stock reaches, if the whole addition raises output by at least depreciation plus interest on it. Without the replacement, rounding traps a firm at the size where it wears out one unit a tick and adds one. The rule looks one tick ahead with the present crew.

Firms sell at the auction for goods, any number of units each, one unit of each firm before the next of any, and after agents who ask the same. They ask a tenth less than the last price. If nothing is sold, the price they expect falls by a tenth. This rule replaces a pricing strategy: firms do not hold goods back for a better price, so competition among them is assumed and not found. ADR 12 has another. The price before the first sale is zero, which means unknown, and firms hire nobody.

Each firm has one owner, first the founder with the same number. A firm keeps its founding cash and pays all else to its debt and then its owner. Firms cannot merge or be sold. Without living people they stand still.

## ADR 10: a bank that creates money

One bank lends to firms, and only to pay wages and, as in ADR 18, materials. As banks [do](https://www.bankofengland.co.uk/quarterly-bulletin/2014/q1/money-creation-in-the-modern-economy), it lends new money, and paying debt off destroys it, so money is no longer constant: everything held equals what was founded or issued, less what was lost, plus debt and the bank's deficit. The oracle checks this sum every tick in addition to the accounts.

A firm can owe up to `collateral` of its capital at the last price. All loans together are limited to `leverage` times the bank's own money, and each firm may draw an equal part of what is left. Interest is rounded up and goes to the vault. A firm that cannot pay it is bankrupt: the bank takes its cash, writes the rest off, and an owner drawn by lot continues without debt. The capital stays, so a default destroys claims and no goods.

The bank covers a loss by destroying money from its vault. What the vault cannot cover stays on its books as a deficit, during which it lends nothing, and later interest goes there first. Money of a failed loan therefore stays in circulation, but debt and deficit together can never exceed the reserve times the highest leverage the bank has had, and so never `Config::LEVERAGE_MAX` times the reserve, which bounds all money. An intervention can lower leverage below the debt; the bank then lends nothing until enough is repaid. The vault never has money while there is a deficit.

The bank belongs to everyone. What it holds above its founding reserve is paid out equally each tick, after any interest on deposits. Agents cannot borrow or run on the bank; ADR 16 lets them deposit.

## ADR 11: voting on a tax

With `vote`, people set a flat income tax. At each assessment, before anyone pays, those whose income since the last one is below the mean want the rate one step higher, those above it want it one step lower, and the heavier side wins; a tie changes nothing. This is the choice of a person who counts on an equal share of the revenue and expects nobody to respond. The voters of [Meltzer and Richard](https://doi.org/10.1086/261013) foresee that a tax discourages work and choose less; these do not. Votes count per person or per unit of cash. The new rate applies at once. The institution is given and only its outcome emerges: agents cannot found, leave, or change it.

## ADR 12: firms that set prices, open, and close

Two settings of an industry, both off by default, replace assumptions of ADR 9 with decisions.

With `adjustment`, each firm has its own least price. If it had goods to sell and sold them all, it raises that price by this share, and otherwise lowers it by as much, by at least one unit of money. Before its first sale it asks what ADR 9 says. Cheaper firms sell first; at one price they still take turns. A firm knows only its own stock and price, not demand or its rivals. In a uniform auction the price is a reservation: a firm may be paid more. It can hold goods back, and with few firms it does. Firms still value a further worker at the last market price, and the bank values capital so.

With `patience`, owners and founders share one horizon in ticks. An owner closes a firm that for that long has neither paid a dividend nor ended a tick with more capital. Growth counts, because otherwise owners would close firms for investing. The bank takes the firm's cash up to its debt and bears the rest as in ADR 10; the owner gets the remaining cash and the goods. Capital is scrapped, so a founder's stake in it is sunk. A bankrupt firm goes on under its next owner as before, and its waiting time runs on.

At the end of a tick firms open, at most `entrants` per good and by default one. One more firm must promise to earn back its capital within the horizon: the profit of the best crew it could pay from its founding cash, after wear, at the last price and wage and with the next tick's technology. If nobody worked, the wage is the least that anyone asked. Founders are drawn by lot among those who can give the founding cash and capital and still have more than a tick's food of that good, and nobody opens two for the same good in one tick. They get the lowest free numbers that make the good. Nobody forms a partnership or borrows for it, and founders ignore that others may enter too. The limit is an institution and not a finding: where entry pays in every tick, it sets how fast the number of firms grows, so a study of entry should vary it. A world never has more than `Config::FIRMS_MAX`.

Money is counted in whole units, so prices cannot fall below one. A founder can have up to 2^24 units, and all of them together 2^44, which keeps every sum within its bounds. When firms make a hundred times as much, results depend on this floor, and an experiment has to report where it is reached.

## ADR 13: Python for research

The package has one class for one world and one function for many, over the same experiment code as the command line. A study in Python stays in memory and writes no manifest; for files that can be replayed, use the command line. Names and defaults of settings come from the engine, so there is one list to keep.

Tables hold missing values where a statistic does not exist, while the Parquet files keep their zeros, so that earlier files stay comparable. Estimates come from the same Rust function as the command line's. The interpreter lock is released while worlds run, and the native code looks for an interrupt between ticks.

The base install needs `NumPy` and `pandas` alone. Environments for learning load on first use, because most research needs neither Gymnasium nor `PettingZoo`.

## ADR 14: published models stand apart

`crates/classics` holds models with known answers. Two have no map and none has a tick like that of ADR 1: the book's sugarscape moves people one after another, each seeing where the earlier ones went, and replaces the dead at once. Building them into the engine would add settings that no economy uses. They share the engine's `Draws`, each under a `Purpose` of its own, and the statistics of `crates/metrics`, because those are what they test. `sugarscape classic` runs them from TOML. It writes no manifest: a table of a small model is repeated by running it again.

A model is accepted with a number that somebody else derived or published, and its page says whether that was reproduced, in part, or not. Where a theory can be solved exactly or numerically, E2E compares with the solution and not with an earlier run.

## ADR 15: precision and rounding

Every quantity in the engine is a whole number. A remainder never disappears: each rule below says who bears it, and the audit in ADR 1 would report a unit that went missing. Rates are in basis points, one ten-thousandth, and every product of a rate and a sum is computed in 128 bits before it is divided.

| Quantity | Unit | Rounding, and who bears it |
| --- | --- | --- |
| goods, regrowth, metabolism, capital | one unit | none; they are only added and moved |
| capacities of the map | one unit | the square root of the distance to a peak rounds down, so terraces are at least as high as the exact slope |
| output of a firm | one hundred-millionth of a unit until the end of the tick | the square roots round down; then a firm's output rounds down to whole units and the fraction is not carried over |
| wear | one unit | down, for the firm: capital whose share is below one unit does not wear out |
| capital destroyed by an intervention | one unit | down, for the firm, which keeps at least one unit |
| an estate | one unit, one coin | equal parts, leftovers to the eldest children |
| the price of a child | one unit | half each, the odd unit to the proposer |
| barter price | whole units per unit | the limits round so that both sides still gain; the deal settles at the mean, rounded down for the buyer |
| bids and asks | one coin | bids down and asks up, so rounding prevents trades and never forces one |
| least wage | one coin | up for each good, for the worker |
| clearing price and wage | one coin | the middle of the possible prices, down for the buyer |
| last price of a good | one coin | revenue by units sold, down |
| a firm's own price | one coin | moves by a share rounded down, but by at least one |
| taxes | one coin | down, for whoever pays |
| transfers, and what the bank pays out | one coin | equal parts rounded down; the rest stays in the treasury or the vault |
| a credit line, and a firm's part of what the bank can lend | one coin | down, for the bank |
| interest | one coin | up, for the bank: any debt at a positive rate costs at least one coin |
| a deposit | one coin | down, for the saver: the rest of their share stays in cash |
| materials used | one unit | up, against the firm: a tick's output uses whole units, and the firm makes only what its materials cover |
| what a unit adds | one coin | down: the materials in a unit are counted at the input's price, rounded down |
| a bid for materials | one coin | down, for the firm |
| interest on deposits | one coin | down, for the bank; when it falls short, equal shares of what is owed, rounded down, and the rest stays in the vault |
| identities, ages, ticks | one | none |

Statistics in `crates/metrics` are floating point and never return to the engine.

Two of these rules can shape a result. First, prices, wages and taxes are coarse when a unit of goods costs a few coins. `experiments/scales.toml` counts the same economy in coins of four sizes, which changes nothing but rounding, and any study in which prices fall far should be repeated that way: multiply `cash`, the cash of firms, the bank's `reserve`, the `transfer`, the `mint`, and the thresholds of tax brackets by one factor. Second, a firm loses up to one unit of output per tick. With default productivity, one worker and the founding capital of 100, that is 0.6 of 12.6 units, or 5%; for large firms it is nothing.

Goods have no such factor. An auction sells one unit per buyer and round, barter exchanges one unit per deal, and firms grow by at least one unit of capital, so a world with ten times the goods is another economy and not the same one in finer units.

## ADR 16: deposits and saving

With `saving`, people keep that share of their money, cash and deposits together, at the bank, rounded down. At the end of each reckoning, after the bank has paid, each saver deposits or withdraws until the deposit is that share again. The bank keeps every deposit whole and still lends only by creating money against its own funds, as in ADR 10: a deposit is matched by the cash handed in, so deposits fund no loan, a default cannot reach them, and there is nothing to run on. What saving changes is who receives the bank's earnings, and how much money people hold as cash.

The bank promises `deposit_rate` per tick on each deposit, rounded down, and pays it from what it holds above its founding reserve, before the public gets anything. Interest on deposits is income, and it stays on deposit. When the bank holds less than is due, each depositor gets the same share of what is owed, rounded down; the rest is reported as `unpaid` and forgiven, and what does not divide stays in the vault. The reserve is never touched, because a bank that paid more than it earned would soon lend nothing. A high rate therefore hands the bank's earnings to depositors in proportion to their deposits, where without saving they go to everyone equally.

Deposits count as money everywhere except at the market: in preferences, least wages, the wealth tax, the means test of transfers, and votes by cash. Taxes and a founder's stake come out of cash first and then out of the deposit. Bids at an auction are limited to cash, because a round of auctions does not wait for the bank.

Saving is a fixed share and not a decision. Agents do not respond to the rate, and the share stands in for a motive the model lacks, as `thrift` does in ADR 6. Nothing in the model sets the rate either: it is the bank's promise, and the bank cannot fail on it.

## ADR 17: change a running world

`Simulation::intervene` changes a world between two ticks, in nine ways: a government's policy, inheritance, regrowth, the limit on barter, the productivity and the automation of firms, how many firms may open per good and tick, the bank's leverage, interest and collateral, and the destruction of a share of every firm's capital. Each changes a setting from which nothing in the state was derived, or a stock through a sink of its own, so the result is a world the engine could have reached, and its snapshot restores. Everything else in `Config` is structural: traits were drawn from their ranges at birth, the map from its size and capacities, money from the founding cash, the reserve and the mint, firms from their number and founding capital, and deposits from `credit.saving`, which also decides what a snapshot holds. A different value would need a different past, so a running world refuses it. `credit.deposit_rate` could change without harm, since past interest is only a flow, but no intervention changes it, so a study refuses it as structural too. `ties` could change without harm to the state, but it is a rule of the model and not of the economy, and a history that switches rules belongs to neither model, so it is structural too. The engine also refuses a change to an institution the world lacks or a value outside the limits, and leaves the state as it was.

Destroyed capital goes to the sink `razed`, and `intervene` audits the change as it audits a tick. The share rounds down, and a firm keeps at least one unit, because one without capital is a closed firm (ADR 12). Debt stays, so a firm whose collateral shrank borrows less. Debt above a lowered leverage also stays, and the bank lends nothing until it is repaid. For that reason the bounds by which a snapshot shows that its state was reachable use the limits of productivity, automation and leverage, not their present values: lowering productivity cannot undo goods already made. The check is looser by that much. DST plants each old bound and finds a world it would wrongly reject.

A study gives an arm its changes in two ways. With a branch, an arm whose world differs from the first arm's lives in the first arm's world and takes the differences as interventions at the branch. `interventions` in an arm adds changes at later ticks, by the same dotted names, with `destroy_capital` in basis points. A structural difference is refused with its name and the list of what may change. Arms that agree on every shock and change up to a tick share their past up to it (ADR 3), so a nested branch is an arm whose changes extend another's. E2E runs four nested arms with and without a branch, requires the same bytes in every file, and compares the deepest arm with a world stepped by hand. In Python, `Economy.intervene` takes the same changes as typed objects, and `Economy.replay` founds the world again and repeats its course, so forks of forks can be checked against one run from tick zero.

**What a paired counterfactual estimates.** Two branches of one seed share the past and every random draw that both make (ADR 2). Their difference is the effect of the intervention in that one world, and it is one observation: seeds are the replications, and `compare` gives an interval over seeds, never over agents or ticks. The draws stay common after the branch, but they decide different things once the branches differ, so the pairing narrows the interval only while the branches respond alike. A branched comparison conditions on the shared past. It describes worlds that reached the branch in that state, which is not the same population as worlds founded under each policy, and an arm that dies out leaves the comparison of inequality, so `compare` counts extinct worlds beside it. Several outcomes and arms are tested at once, and `compare` adjusts their p-values by Holm's method; the intervals are not adjusted.

**Copying beats sharing.** `sugarscape fork` founds a world, runs it for 100 ticks, copies it nine times, and then follows two branches that differ by one intervention: regrowth from 1 to 2 in the default rules, which starve about two founders in three, and an income tax from 25% to 50% in the full economy of `--workload full`, which takes effect at the next assessment. Measured once on the machine of the README with `sugarscape fork --agents N --workload W`, before 5188a1d made agents choose cells in the order of their homes, which speeds a tick of a million agents up to twice and copies not at all:

| Workload, founders | Alive at the fork | State | Memory per copy | Copy | Tick | Pages rewritten in one tick by the unchanged branch | Pages that differ between branches after 1, 10, 100 ticks | Agents that differ after 10 ticks |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| default, 10,000 | 3,563 | 0.45 MB | 1.0 MB | 0.56 ms | 0.36 ms | 100% | 100%, 100%, 100% | 84% |
| default, 100,000 | 35,212 | 4.4 MB | 9.8 MB | 5.0 ms | 6.2 ms | 100% | 100%, 100%, 100% | 84% |
| default, 1,000,000 | 346,334 | 44 MB | 97 MB | 54 ms | 130 ms | 99% | 99%, 99%, 99% | 83% |
| full, 10,000 | 14,269 | 0.65 MB | 1.9 MB | 0.87 ms | 7.7 ms | 94% | 1%, 57%, 97% | 100% |
| full, 100,000 | 124,453 | 6.4 MB | 18 MB | 9.6 ms | 138 ms | 92% | 0%, 56%, 96% | 100% |
| full, 1,000,000 | 839,423 | 47 MB | 143 MB | 109 ms | 1,462 ms | 84% | 0%, 40%, 91% | 100% |

State is the canonical snapshot; a page is 4,096 of its bytes, the unit a copy-on-write fork would share. A copy costs between a fourteenth of a tick and 1.6 ticks, so an arm that runs 100 ticks after its branch spends at most 1.6% of its time being copied. Copy-on-write by pages would save almost nothing: the branch that changed nothing still rewrites 84% to 100% of the pages in its first tick, because every cell regrows and every survivor eats. Where regrowth differs, only 17% to 24% of cells differ, but they are spread over almost every page. Sharing cell by cell would need an indirection in the scan that chooses cells, and agents differ almost entirely within ten ticks of a policy that reaches them. The branches therefore copy whole worlds. A copy holds two to three times the state, because it also copies buffers that every tick refills; leaving those out is the cheapest saving, and it is not built.

## ADR 18: materials

With `materials`, every unit a firm makes uses up that many basis points of a unit of the other good: the makers of sugar need spice, and the makers of spice need sugar. The two industries supply each other, as in an input–output table with fixed coefficients and no substitution, which needs a world with both goods. There are still only two goods. A third, made only by firms, would need every basket, preference, barter rule, and choice of a cell to count more goods, and would make the economy another one.

The rate stays below one whole unit. Each industry must sell its unit for more than the materials in it, so with a whole unit or more sugar would have to cost more than spice and spice more than sugar, and neither could pay a wage: the table must satisfy the Hawkins–Simon condition. When an earlier draft counted materials in whole units, no firm employed anyone at tick 500 in any of six seeds.

Firms buy materials at the auction for the good, from people and from the other industry's firms, at the same price as everyone. Each firm wants what it lacks to make in the next tick what its crew of this tick could, plus a tenth of the crew and at least one worker. It bids a tenth above the good's last price, but never more than what a unit of materials makes at the last price of its own product, for as many units as its cash and its credit line pay, and nothing while that is zero. What cash does not cover, the firm borrows as for wages in ADR 10. Without the loan, a firm that keeps the 5,000 of `industry.cash` could not buy one unit once prices passed that, and with a tenth of a unit in seed 101, one of those that tuned the materials study, no firm employed anyone at tick 11. At an equal price people come first, and firms take one unit each before the next of any. Firms pay no sales tax on materials, as purchases for production are exempt from most sales taxes.

A firm makes no more than its materials allow, and bids for no worker whose output it could not make. Materials keep, and a firm replaces what it uses, so a worker is worth what their output adds at the last prices: the price of the product less its materials at the price of the input. A founder counts the materials the same way when asking whether a firm pays back, and a new firm starts without any. An owner who closes a firm gets its materials back. Investment ignores them.

Because firms buy for the next tick, a firm can lack materials when its demand grows, and keep some it no longer needs when its demand shrinks; nobody sells materials back. A firm's need follows its crew, and its crew is limited by its materials, so a firm without a stock of them can add a tenth of its crew a tick, and at least one worker.
