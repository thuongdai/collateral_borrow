#![no_std]
use soroban_sdk::{contract, contractimpl, Address, Env, Map, Symbol, Vec};

/// `collateral_borrow` is a non-custodial, over-collateralized lending
/// protocol implemented as a single Soroban smart contract. Users lock
/// digital assets as collateral, draw loans up to a configurable
/// collateralization ratio, and repay at any time to free their
/// collateral. Outstanding debt accrues a per-second linear interest
/// rate, and any address may liquidate a position that has fallen below
/// the protocol's safety threshold.
///
/// All real token transfer is intentionally out of scope for the MVP:
/// collateral and debt balances are kept in contract storage and act as
/// a clean, on-chain ledger that a later iteration can wire up to the
/// Stellar Asset Contract.
#[contract]
pub struct CollateralBorrow;

#[contractimpl]
impl CollateralBorrow {
    /// Initialize the lending protocol. Must be called exactly once
    /// before any other function. `admin` is stored for future
    /// governance hooks. `collateral_ratio_bps` is the minimum ratio
    /// (collateral * 10000 / debt) a position must maintain;
    /// `liquidation_threshold_bps` is the ratio below which a position
    /// becomes eligible for liquidation; `interest_rate_bps_per_sec` is
    /// the per-second linear interest rate applied to outstanding debt
    /// at accrual time.
    pub fn initialize(
        env: Env,
        admin: Address,
        collateral_ratio_bps: u32,
        liquidation_threshold_bps: u32,
        interest_rate_bps_per_sec: u32,
    ) {
        if env.storage().instance().has(&"INIT") {
            panic!("already initialized");
        }
        admin.require_auth();
        if collateral_ratio_bps < liquidation_threshold_bps {
            panic!("ratio must be >= liquidation threshold");
        }
        env.storage().instance().set(&"ADMIN", &admin);
        env.storage().instance().set(&"RATIO", &collateral_ratio_bps);
        env.storage().instance().set(&"LIQ", &liquidation_threshold_bps);
        env.storage().instance().set(&"INTEREST", &interest_rate_bps_per_sec);
        env.storage().instance().set(&"LAST", &env.ledger().timestamp());
        env.storage().instance().set(&"INIT", &true);
    }

    /// Lock `amount` of `asset` as collateral on behalf of `user`.
    /// The function is bookkeeping-only: in a production deployment the
    /// collateral asset contract `transfer` would be invoked here so
    /// the protocol actually custodies the underlying tokens.
    pub fn deposit_collateral(env: Env, user: Address, asset: Symbol, amount: i128) {
        user.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        let mut collaterals: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"COLLATERALS")
            .unwrap_or(Map::new(&env));
        let mut user_col = collaterals.get(user.clone()).unwrap_or(Map::new(&env));
        let prev = user_col.get(asset.clone()).unwrap_or(0);
        user_col.set(asset.clone(), prev + amount);
        collaterals.set(user.clone(), user_col);
        env.storage().instance().set(&"COLLATERALS", &collaterals);
    }

    /// Borrow `amount` of `asset` against `user`'s deposited
    /// collateral. Existing debt is interest-accrued first, the new
    /// amount is added to the user's debt for `asset`, and the
    /// transaction reverts if the resulting position would fall below
    /// the configured minimum collateralization ratio.
    pub fn borrow(env: Env, user: Address, asset: Symbol, amount: i128) {
        user.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        Self::accrue_interest(&env);
        let min_ratio: u32 = env.storage().instance().get(&"RATIO").unwrap();

        let mut debts: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"DEBTS")
            .unwrap_or(Map::new(&env));
        let mut user_debt = debts.get(user.clone()).unwrap_or(Map::new(&env));
        let prev = user_debt.get(asset.clone()).unwrap_or(0);
        user_debt.set(asset.clone(), prev + amount);
        debts.set(user.clone(), user_debt);
        env.storage().instance().set(&"DEBTS", &debts);

        if !Self::check_ratio(&env, &user, min_ratio) {
            panic!("insufficient collateral");
        }
    }

    /// Repay `amount` of `asset` against `user`'s outstanding debt.
    /// Accrues interest first, then reduces the user's debt for
    /// `asset`. Overpayment is forgiven — the resulting debt entry is
    /// floored at zero.
    pub fn repay(env: Env, user: Address, asset: Symbol, amount: i128) {
        user.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        Self::accrue_interest(&env);

        let mut debts: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"DEBTS")
            .unwrap_or(Map::new(&env));
        let mut user_debt = debts.get(user.clone()).unwrap_or(Map::new(&env));
        let prev = user_debt.get(asset.clone()).unwrap_or(0);
        let new_debt = if amount >= prev { 0 } else { prev - amount };
        user_debt.set(asset.clone(), new_debt);
        debts.set(user.clone(), user_debt);
        env.storage().instance().set(&"DEBTS", &debts);
    }

    /// Withdraw `amount` of `asset` from `user`'s collateral balance.
    /// Reverts when the user does not hold enough of that asset, or
    /// when the resulting position would breach the minimum
    /// collateralization ratio.
    pub fn withdraw_collateral(env: Env, user: Address, asset: Symbol, amount: i128) {
        user.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        let mut collaterals: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"COLLATERALS")
            .unwrap_or(Map::new(&env));
        let mut user_col = collaterals.get(user.clone()).unwrap_or(Map::new(&env));
        let prev = user_col.get(asset.clone()).unwrap_or(0);
        if prev < amount {
            panic!("not enough collateral");
        }
        user_col.set(asset.clone(), prev - amount);
        collaterals.set(user.clone(), user_col);
        env.storage().instance().set(&"COLLATERALS", &collaterals);

        let min_ratio: u32 = env.storage().instance().get(&"RATIO").unwrap();
        if !Self::check_ratio(&env, &user, min_ratio) {
            panic!("withdrawal would undercollateralize");
        }
    }

    /// Return `user`'s current collateralization ratio in basis points,
    /// defined as `collateral * 10000 / debt`. When the user carries no
    /// debt the function returns `u32::MAX`, which frontends should
    /// render as "infinite health" / "no position open".
    pub fn health_factor(env: Env, user: Address) -> u32 {
        let debt = Self::total_debt(&env, &user);
        if debt == 0 {
            return u32::MAX;
        }
        let collateral = Self::total_collateral(&env, &user);
        let ratio = (collateral * 10000i128) / debt;
        ratio as u32
    }

    /// Liquidate `user`'s position once it has fallen below the
    /// configured liquidation threshold. `liquidator` may be any
    /// address and is the only party required to authorize the call,
    /// so liquidation is fully permissionless. In a production
    /// deployment the liquidator would repay the user's debt and seize
    /// a discounted portion of the collateral; this MVP zeros out the
    /// user's debt and collateral balances as a simplified
    /// liquidation accounting model that is safe and easy to reason
    /// about.
    pub fn liquidate(env: Env, liquidator: Address, user: Address) {
        liquidator.require_auth();
        let liq_threshold: u32 = env.storage().instance().get(&"LIQ").unwrap();
        let hf = Self::health_factor(env.clone(), user.clone());
        if hf >= liq_threshold {
            panic!("position is healthy");
        }

        let mut debts: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"DEBTS")
            .unwrap_or(Map::new(&env));
        debts.remove(user.clone());
        env.storage().instance().set(&"DEBTS", &debts);

        let mut collaterals: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"COLLATERALS")
            .unwrap_or(Map::new(&env));
        collaterals.remove(user.clone());
        env.storage().instance().set(&"COLLATERALS", &collaterals);
    }

    // ---- internal helpers ----

    fn accrue_interest(env: &Env) {
        let rate_bps: u32 = env.storage().instance().get(&"INTEREST").unwrap_or(0u32);
        let now = env.ledger().timestamp();
        let last: u64 = env.storage().instance().get(&"LAST").unwrap_or(now);
        if now <= last || rate_bps == 0 {
            return;
        }
        let elapsed: i128 = (now - last) as i128;

        let mut debts: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"DEBTS")
            .unwrap_or(Map::new(env));
        let users: Vec<Address> = debts.keys();
        for u in users.iter() {
            let user_debt = debts.get(u.clone()).unwrap();
            let assets: Vec<Symbol> = user_debt.keys();
            let mut updated: Map<Symbol, i128> = Map::new(env);
            for a in assets.iter() {
                let v = user_debt.get(a.clone()).unwrap_or(0);
                let new_v = if v > 0 {
                    v + (v * (rate_bps as i128) * elapsed) / 10000i128
                } else {
                    v
                };
                updated.set(a.clone(), new_v);
            }
            debts.set(u.clone(), updated);
        }
        env.storage().instance().set(&"DEBTS", &debts);
        env.storage().instance().set(&"LAST", &now);
    }

    fn total_collateral(env: &Env, user: &Address) -> i128 {
        let collaterals: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"COLLATERALS")
            .unwrap_or(Map::new(env));
        let user_col = collaterals.get(user.clone()).unwrap_or(Map::new(env));
        let keys: Vec<Symbol> = user_col.keys();
        let mut total: i128 = 0;
        for k in keys.iter() {
            total += user_col.get(k.clone()).unwrap_or(0);
        }
        total
    }

    fn total_debt(env: &Env, user: &Address) -> i128 {
        let debts: Map<Address, Map<Symbol, i128>> = env
            .storage()
            .instance()
            .get(&"DEBTS")
            .unwrap_or(Map::new(env));
        let user_debt = debts.get(user.clone()).unwrap_or(Map::new(env));
        let keys: Vec<Symbol> = user_debt.keys();
        let mut total: i128 = 0;
        for k in keys.iter() {
            total += user_debt.get(k.clone()).unwrap_or(0);
        }
        total
    }

    fn check_ratio(env: &Env, user: &Address, min_ratio_bps: u32) -> bool {
        let debt = Self::total_debt(env, user);
        if debt == 0 {
            return true;
        }
        let collateral = Self::total_collateral(env, user);
        let ratio = (collateral * 10000i128) / debt;
        (ratio as u32) >= min_ratio_bps
    }
}
