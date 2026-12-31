//! How much each address stored lately, for limits longer than the minute a rate limit
//! binding counts. The count is kept in the object's storage, so it holds when the object
//! leaves memory.
//!
//! An address is kept only as a hash, keyed with a random secret that the object makes for
//! itself. Entries expire, and with the last one the secret goes too, so the next hash of the
//! same address is a different one.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use worker::{Result, SqlStorage, SqlStorageValue, State};

use crate::random_hex;

/// An address as it is counted: 128 bits of a SHA-256 keyed with `secret`, which always has
/// the same length.
pub fn hashed(secret: &str, address: &str) -> String {
    let digest = Sha256::new()
        .chain_update(secret)
        .chain_update(address)
        .finalize();
    digest[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// The tables behind the count, in the object's own storage.
pub struct Senders(SqlStorage);

impl Senders {
    pub fn of(state: &State) -> Senders {
        Senders(state.storage().sql())
    }

    /// Makes the tables when they are not there yet.
    pub fn prepare(&self) {
        for table in [
            "CREATE TABLE IF NOT EXISTS senders (
                key TEXT NOT NULL,
                item TEXT NOT NULL,
                at INTEGER NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS sender_secret (value TEXT NOT NULL)",
        ] {
            if let Err(err) = self.0.exec(table, None) {
                worker::console_error!("a senders table could not be made: {err}");
            }
        }
    }

    /// The key `address` is counted under.
    pub fn key(&self, address: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct Secret {
            value: String,
        }
        let kept: Vec<Secret> = self
            .0
            .exec("SELECT value FROM sender_secret", None)?
            .to_array()?;
        let secret = match kept.into_iter().next() {
            Some(secret) => secret.value,
            None => {
                let value = random_hex()? + &random_hex()?;
                self.0.exec(
                    "INSERT INTO sender_secret (value) VALUES (?)",
                    vec![value.as_str().into()],
                )?;
                value
            }
        };
        Ok(hashed(&secret, address))
    }

    /// Counts one more under `key`. `item` is what was stored, when the count depends on
    /// what becomes of it.
    pub fn add(&self, key: &str, item: &str, at: i64) -> Result<()> {
        self.0.exec(
            "INSERT INTO senders (key, item, at) VALUES (?, ?, ?)",
            vec![key.into(), item.into(), at.into()],
        )?;
        Ok(())
    }

    /// How many entries `key` has, with an extra condition in SQL.
    pub fn count(&self, key: &str, and: &str, values: Vec<SqlStorageValue>) -> Result<i64> {
        let mut bound = vec![key.into()];
        bound.extend(values);
        count(
            &self.0,
            &format!("SELECT COUNT(*) AS n FROM senders WHERE key = ? AND {and}"),
            bound,
        )
    }

    /// How many entries there are from everybody.
    pub fn count_all(&self) -> Result<i64> {
        count(&self.0, "SELECT COUNT(*) AS n FROM senders", None)
    }

    /// Drops the entries a condition in SQL names. Says whether any are left.
    pub fn expire(&self, which: &str, values: Vec<SqlStorageValue>) -> Result<bool> {
        self.0
            .exec(&format!("DELETE FROM senders WHERE {which}"), values)?;
        let left = self.count_all()? > 0;
        if !left {
            self.0.exec("DELETE FROM sender_secret", None)?;
        }
        Ok(left)
    }
}

/// The one number, named `n`, a query answers.
pub fn count(
    sql: &SqlStorage,
    query: &str,
    values: impl Into<Option<Vec<SqlStorageValue>>>,
) -> Result<i64> {
    #[derive(Deserialize)]
    struct Count {
        n: i64,
    }
    Ok(sql.exec(query, values.into())?.one::<Count>()?.n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_depends_on_the_secret_and_never_shows_the_address() {
        let (one, other) = ("1".repeat(64), "2".repeat(64));
        let key = hashed(&one, "198.51.100.7");
        assert_eq!(key.len(), 32);
        assert_eq!(key, hashed(&one, "198.51.100.7"));
        assert_ne!(key, hashed(&one, "198.51.100.8"));
        assert_ne!(key, hashed(&other, "198.51.100.7"));
        assert!(!key.contains("198"));
    }
}
