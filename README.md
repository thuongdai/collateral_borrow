# collateral_borrow

## Project Title
collateral_borrow

## Project Description
`collateral_borrow` is a non-custodial, over-collateralized DeFi lending protocol implemented as a single Soroban smart contract on the Stellar network. Borrowers lock digital assets as collateral, draw loans up to a configurable collateralization ratio, and repay at any time to free their collateral. Outstanding debt accrues a per-second linear interest rate, and any address may trigger a liquidation once a position falls below the protocol's safety threshold. Because Stellar settles in roughly five seconds for a fraction of a cent, the protocol can run continuous-time interest and frequent liquidations without the gas overhead that makes similar designs uneconomical on other chains.

## Project Vision
Our long-term vision is to bring Aave/Compound-style money legos to Stellar's low-fee, fast-finality rails, enabling under-collateralized micro-loans, treasury rebalancing for DAOs, and remittance-backed credit for users in emerging markets who today have no access to traditional credit. The bookkeeping core and risk parameters implemented in this MVP — collateral and debt ledgers, ratio checks, per-second interest, permissionless liquidation — are the foundation for a fully autonomous, oracle-driven lending market that can be extended with isolated asset pools, flash loans, and cross-chain collateral in subsequent iterations.

## Key Features
- **Collateralized borrowing** — users deposit any registered asset symbol and borrow up to the configured minimum collateralization ratio (e.g. 150%).
- **Multi-asset positions** — collateral and debt are tracked per `Symbol`, so a single user can compose diversified collateral and loan portfolios in one position.
- **Automatic interest accrual** — a per-second linear interest rate is applied to every outstanding debt entry on every `borrow` or `repay` call, so the protocol always reflects up-to-date obligations.
- **`health_factor` view** — exposes the user's current collateralization ratio in basis points so any frontend, keeper, or off-chain bot can monitor solvency in real time.
- **Permissionless liquidation** — once a position falls below the liquidation threshold any address can call `liquidate` to clear the debt and unlock the collateral, securing the protocol without a trusted admin.
- **Strict access control** — every state-changing entry point calls `require_auth` on the affected user (or the liquidator), so no one can move another user's funds.

## Contract

- **Network:** Stellar Testnet (Public)
- **Scope:** finance dApp — see `contracts/collateral_borrow/src/lib.rs` for the full collateral_borrow business logic.
- **Functions exposed:** see `Key Features` above and the `pub fn` list in `lib.rs`.
- **Contract ID:** CDKLRFVISSR3DIZZPBFJAPGKDZ33XFX4WCVSJGXOMDHSTUGVZ2WHGM3Z
- **Explorer template:** https://stellar.expert/explorer/testnet/tx/ce2caccfedb928f415d749c01a93bb8c6097b31243fff8b977db4621e52e9f32
- **Screenshot of deployed contract on Stellar Expert:**
![screenshot](https://ibb.co/k21SkmQv)


## Future Scope
- **Real token custody** — call the Stellar Asset Contract `transfer` from inside `deposit_collateral`, `borrow`, and `withdraw_collateral` so the contract actually custodies the underlying assets rather than keeping a bookkeeping ledger.
- **Price-oracle integration** — plug in a Stellar-native oracle (Pyth, Reflector, or a built-in aggregator) so collateral and debt denominated in different assets can be compared in a common unit before applying the ratio check.
- **Utilization-based interest curves** — replace the flat per-second rate with a kinked borrow-rate curve driven by pool utilization, similar to Aave v2, so lenders can earn variable yield.
- **Flash loans** — expose a `flash_loan` entry point backed by a borrower-supplied callback, enabling atomic arbitrage and self-liquidations.
- **Isolated asset markets** — let admins deploy one market per asset, each with its own collateral ratio, liquidation threshold, and interest model, so a risky asset can never contaminate the rest of the system.
- **Frontend dashboard** — build a Soroban React UI that connects via Freighter, surfaces the user's health factor, and lets them deposit, borrow, repay, and withdraw from a browser wallet.
- **Cross-chain collateral** — bridge assets from other chains via a light-client verifier so Stellar users can borrow against BTC, ETH, or stablecoins that originate outside the network.

## Profile

- **Name:** <!-- Fill github name -->
- **Project:** `collateral_borrow` (finance)
- **Built with:** Soroban SDK 25, Rust, Stellar Testnet
