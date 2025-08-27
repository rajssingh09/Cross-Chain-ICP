use ic_cdk::export::candid::Principal;
use ic_cdk_macros::{query, update};
use candid::CandidType;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::cell::RefCell;

type Token = Principal;

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
pub struct Pool {
    pub token0: Token,
    pub token1: Token,
    pub reserve0: u128,
    pub reserve1: u128,
    pub fee_bps: u16,
}

thread_local! {
    static POOLS: RefCell<HashMap<String, Pool>> = RefCell::new(HashMap::new());
}

fn key_of(a: &Token, b: &Token) -> String {
    let ta = a.to_text();
    let tb = b.to_text();
    if ta < tb {
        format!("{}-{}", ta, tb)
    } else {
        format!("{}-{}", tb, ta)
    }
}

fn get_amount_out(amount_in: u128, reserve_in: u128, reserve_out: u128, fee_bps: u16) -> u128 {
    if amount_in == 0 || reserve_in == 0 || reserve_out == 0 {
        return 0;
    }
    let fee_den: u128 = 10_000;
    let amount_in_with_fee = amount_in * (fee_den - fee_bps as u128) / fee_den;
    let numerator = amount_in_with_fee * reserve_out;
    let denominator = reserve_in + amount_in_with_fee;
    numerator / denominator
}

#[update]
fn create_pool(token_a: Token, token_b: Token, fee: Option<u16>) -> String {
    assert!(token_a != token_b, "tokens must differ");
    let key = key_of(&token_a, &token_b);
    POOLS.with(|pools| {
        let mut pools = pools.borrow_mut();
        if pools.contains_key(&key) {
            return key.clone();
        }
        let (t0, t1) = if token_a.to_text() < token_b.to_text() { (token_a, token_b) } else { (token_b, token_a) };
        pools.insert(key.clone(), Pool {
            token0: t0,
            token1: t1,
            reserve0: 0,
            reserve1: 0,
            fee_bps: fee.unwrap_or(30),
        });
        key.clone()
    })
}

#[query]
fn get_pool(token_a: Token, token_b: Token) -> Option<Pool> {
    let key = key_of(&token_a, &token_b);
    POOLS.with(|p| p.borrow().get(&key).cloned())
}

#[update]
async fn seed_liquidity(token_a: Token, token_b: Token, amt_a: u128, amt_b: u128) -> Result<bool, String> {
    // For local testing with mock ledgers, we expect that the mock ledger exposes an "icrc2_transfer_from"
    // that will transfer from the caller to this canister's account.
    let caller = ic_cdk::api::caller();
    let me = ic_cdk::api::id();

    let key = key_of(&token_a, &token_b);
    let mut pool = POOLS.with(|p| p.borrow().get(&key).cloned())
        .ok_or("Pool not found".to_string())?;

    // Build args for transfer_from: minimal shape to match mock ledger
    let from = (caller, Option::<Vec<u8>>::None::<Vec<u8>>);
    let to = (me, Option::<Vec<u8>>::None::<Vec<u8>>);
    let args_in = (from.clone(), to.clone(), amt_a);
    let args_out = (from.clone(), to.clone(), amt_b);

    // Call token_a icrc2_transfer_from
    let res_a = ic_cdk::call(token_a, "icrc2_transfer_from", args_in).await;
    if res_a.is_err() {
        return Err("transfer_from token_a failed".to_string());
    }
    let res_b = ic_cdk::call(token_b, "icrc2_transfer_from", args_out).await;
    if res_b.is_err() {
        return Err("transfer_from token_b failed".to_string());
    }

    // Update reserves assuming token_a maps to reserve0 ordering
    if token_a.to_text() == pool.token0.to_text() {
        pool.reserve0 += amt_a;
        pool.reserve1 += amt_b;
    } else {
        pool.reserve0 += amt_b;
        pool.reserve1 += amt_a;
    }
    POOLS.with(|p| p.borrow_mut().insert(key.clone(), pool));
    Ok(true)
}

#[update]
async fn swap_exact_input(token_in: Token, token_out: Token, amount_in: u128, min_out: u128) -> Result<u128, String> {
    let caller = ic_cdk::api::caller();
    let me = ic_cdk::api::id();
    let key = key_of(&token_in, &token_out);
    let mut pool = POOLS.with(|p| p.borrow().get(&key).cloned())
        .ok_or("No pool".to_string())?;

    let (reserve_in, reserve_out, in_is0) = if token_in.to_text() == pool.token0.to_text() {
        (pool.reserve0, pool.reserve1, true)
    } else {
        (pool.reserve1, pool.reserve0, false)
    };

    let amount_out = get_amount_out(amount_in, reserve_in, reserve_out, pool.fee_bps);
    if amount_out < min_out {
        return Err("Slippage too high".to_string());
    }

    // Pull token_in from caller to this canister
    let from = (caller, Option::<Vec<u8>>::None::<Vec<u8>>);
    let to = (me, Option::<Vec<u8>>::None::<Vec<u8>>);
    let args_in = (from.clone(), to.clone(), amount_in);
    let res_in = ic_cdk::call(token_in, "icrc2_transfer_from", args_in).await;
    if res_in.is_err() {
        return Err("transfer_from failed".to_string());
    }

    // Send token_out from this canister to caller
    let args_out = ((me, Option::<Vec<u8>>::None::<Vec<u8>>), (caller, Option::<Vec<u8>>::None::<Vec<u8>>), amount_out);
    let res_out = ic_cdk::call(token_out, "icrc1_transfer", args_out).await;
    if res_out.is_err() {
        return Err("transfer out failed".to_string());
    }

    if in_is0 {
        pool.reserve0 += amount_in;
        pool.reserve1 -= amount_out;
    } else {
        pool.reserve1 += amount_in;
        pool.reserve0 -= amount_out;
    }
    POOLS.with(|p| p.borrow_mut().insert(key.clone(), pool));
    Ok(amount_out)
}